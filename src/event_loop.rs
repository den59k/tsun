//! The event loop. One thread owns the engine and runs every callback of the program; the loop
//! waits for what comes next and runs it, in node's order. Each turn:
//!
//! 1. **timers**: the ones due when the turn begins, in the order they are due, then the order
//!    they were made; one a callback makes waits for a later turn (its delay is 1 ms at least).
//!    As node's, a timer's times are whole milliseconds: one set at 10.9 ms for 1 ms is due at
//!    11 ms;
//! 2. **finished operations**: blocking work done on the pool of threads (a file read of
//!    node:fs/promises) comes back as its callback, in the order the work finished. The loop
//!    waits here, until the next timer is due or the next operation finishes, when nothing else
//!    is to be done;
//! 3. **immediates** (`setImmediate`): those queued before this step began.
//!
//! After the program's top level and after every callback, the promise jobs run until none is
//! left (`queueMicrotask` queues one); then a promise rejected with no handler ends the program,
//! as does an exception nothing catches: either is printed with its stack, and the exit code is
//! 1. The loop ends when no timer, no immediate and no operation is left.
//!
//! The base is tokio: a current-thread runtime on the engine's thread, which only waits (for a
//! timer, for the channel the pool's threads answer on), and its pool for blocking work. The
//! engine is never touched from another thread: what a worker sends back is plain Rust data,
//! made into values by the callback's `finish` on this thread. Sockets will be tokio's too, on
//! this same thread, each event a callback of step 2.

use std::any::Any;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use tokio::sync::mpsc;
use tsundere_vm::{Context, Exception, Persistent, Value};

use crate::diag::{self, Paths};

/// The threads of the pool for blocking work, as libuv's default (node's).
const POOL_THREADS: usize = 4;

/// A timer's longest delay, as node's (`TIMEOUT_MAX`): a longer one, as a missing, negative or
/// NaN one, is 1 ms.
const TIMEOUT_MAX: f64 = 2_147_483_647.0;

/// Whole milliseconds since the process started: the timers' clock, as libuv's loop time.
fn now_ms() -> u64 {
    crate::runtime::origin().elapsed().as_millis() as u64
}

/// When a timer set at `start` for `delay` ms is due (a fraction of a millisecond is waited out,
/// as node compares a whole number with it).
fn due(start: u64, delay: f64) -> u64 {
    (start as f64 + delay).ceil() as u64
}

/// A function and its arguments, kept until called.
struct Call {
    func: Persistent,
    args: Vec<Persistent>,
}

impl Call {
    fn run<'e>(&self, ctx: &Context<'e>) -> Result<(), Exception<'e>> {
        let args: Vec<Value<'e>> = self.args.iter().map(|a| a.get(ctx)).collect();
        self.func.with(ctx, |f| f.call(ctx, &Value::undefined(), &args)).map(drop)
    }
}

struct Timer {
    id: u32,
    call: Call,
    /// An interval's period, in milliseconds.
    every: Option<f64>,
}

#[derive(Default)]
struct Timers {
    seq: u64,
    /// By when each is due (`now_ms`), then in the order made.
    queue: BTreeMap<(u64, u64), Timer>,
    /// Where each id is in the queue.
    keys: HashMap<u32, (u64, u64)>,
    /// The interval whose callback runs now (out of the queue), and whether it was cleared.
    running: Option<(u32, bool)>,
}

impl Timers {
    fn insert(&mut self, at: u64, t: Timer) {
        self.seq += 1;
        self.keys.insert(t.id, (at, self.seq));
        self.queue.insert((at, self.seq), t);
    }

    /// The first timer due at `now`, taken out.
    fn due(&mut self, now: u64) -> Option<Timer> {
        let (&key, _) = self.queue.first_key_value().filter(|((at, _), _)| *at <= now)?;
        let t = self.queue.remove(&key).expect("the first timer");
        self.keys.remove(&t.id);
        Some(t)
    }
}

/// What a worker sends back: the operation's number and its result.
type Finished = (u64, Box<dyn Any + Send>);

/// What runs on the engine's thread with an operation's result.
type Finish = Box<dyn for<'a> FnOnce(&Context<'a>, Box<dyn Any + Send>) -> Result<(), Exception<'a>>>;

/// The loop's state, shared by the native functions that add to it.
pub struct Loop {
    runtime: OnceCell<tokio::runtime::Runtime>,
    next_id: Cell<u32>,
    timers: RefCell<Timers>,
    /// By id, so in the order queued.
    immediates: RefCell<BTreeMap<u32, Call>>,
    next_op: Cell<u64>,
    /// The operations in flight, by number: what to do with each result.
    ops: RefCell<HashMap<u64, Finish>>,
    send: mpsc::UnboundedSender<Finished>,
    receive: RefCell<Option<mpsc::UnboundedReceiver<Finished>>>,
    /// The promises rejected with no handler (yet): the promise's identity, the promise, the reason.
    rejected: RefCell<Vec<(usize, Persistent, Persistent)>>,
}

impl Default for Loop {
    fn default() -> Loop {
        let (send, receive) = mpsc::unbounded_channel();
        Loop {
            runtime: OnceCell::new(),
            next_id: Cell::new(0),
            timers: RefCell::default(),
            immediates: RefCell::default(),
            next_op: Cell::new(0),
            ops: RefCell::default(),
            send,
            receive: RefCell::new(Some(receive)),
            rejected: RefCell::default(),
        }
    }
}

/// A delay as node takes it: 1 ms unless it is a number from 1 to `TIMEOUT_MAX`.
pub fn delay(ms: f64) -> f64 {
    if (1.0..=TIMEOUT_MAX).contains(&ms) { ms } else { 1.0 }
}

impl Loop {
    fn runtime(&self) -> &tokio::runtime::Runtime {
        self.runtime.get_or_init(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .max_blocking_threads(POOL_THREADS)
                .thread_name("tsun-pool")
                .build()
                .expect("tsun's event loop starts")
        })
    }

    fn id(&self) -> u32 {
        let id = self.next_id.get().wrapping_add(1).max(1);
        self.next_id.set(id);
        id
    }

    fn call(ctx: &Context<'_>, func: &Value<'_>, args: &[Value<'_>]) -> Call {
        Call { func: ctx.persist(func), args: args.iter().map(|a| ctx.persist(a)).collect() }
    }

    /// `setTimeout` / `setInterval`: `func(...args)` after `after` (every `after` for an
    /// interval); the timer's id.
    pub fn set_timer(&self, ctx: &Context<'_>, func: &Value<'_>, args: &[Value<'_>], after: f64, repeat: bool) -> u32 {
        let id = self.id();
        let t = Timer { id, call: Loop::call(ctx, func, args), every: repeat.then_some(after) };
        self.timers.borrow_mut().insert(due(now_ms(), after), t);
        id
    }

    /// `clearTimeout` / `clearInterval`: the timer goes, also an interval whose callback runs.
    pub fn clear_timer(&self, id: u32) {
        let mut timers = self.timers.borrow_mut();
        if let Some(k) = timers.keys.remove(&id) {
            timers.queue.remove(&k);
        } else if let Some((running, cleared)) = &mut timers.running
            && *running == id
        {
            *cleared = true;
        }
    }

    /// `setImmediate`: `func(...args)` in the loop's next check step; its id.
    pub fn set_immediate(&self, ctx: &Context<'_>, func: &Value<'_>, args: &[Value<'_>]) -> u32 {
        let id = self.id();
        self.immediates.borrow_mut().insert(id, Loop::call(ctx, func, args));
        id
    }

    pub fn clear_immediate(&self, id: u32) {
        self.immediates.borrow_mut().remove(&id);
    }

    /// Runs `work` on the pool of threads; when it is done, `finish` runs on the engine's thread
    /// with its result, as a callback of the loop (the jobs it leaves run after it).
    pub fn spawn<T, W, F>(&self, work: W, finish: F)
    where
        T: Send + 'static,
        W: FnOnce() -> T + Send + 'static,
        F: for<'a> FnOnce(&Context<'a>, T) -> Result<(), Exception<'a>> + 'static,
    {
        let id = self.next_op.get() + 1;
        self.next_op.set(id);
        let finish: Finish = Box::new(move |ctx, result| finish(ctx, *result.downcast::<T>().expect("an operation's own result")));
        self.ops.borrow_mut().insert(id, finish);
        let send = self.send.clone();
        self.runtime().spawn_blocking(move || {
            // The loop may be gone (the program called `exit`): then nobody waits for this.
            let _ = send.send((id, Box::new(work())));
        });
    }

    /// The engine's rejection listener: a promise rejected with no handler is kept until the jobs
    /// are done; one handled meanwhile goes.
    pub fn on_rejection(&self, ctx: &Context<'_>, promise: &Value<'_>, reason: &Value<'_>, handled: bool) {
        let id = promise.identity().unwrap_or(0);
        let mut r = self.rejected.borrow_mut();
        if handled {
            r.retain(|(i, _, _)| *i != id);
        } else {
            r.push((id, ctx.persist(promise), ctx.persist(reason)));
        }
    }

    /// After a callback (`result`, what it threw): the jobs, then the rejections nothing handled.
    /// `Err` is the exit code, the error printed.
    fn settle(&self, ctx: &Context<'_>, paths: &Paths, result: Result<(), Exception<'_>>) -> Result<(), i32> {
        let uncaught = |e: &Exception<'_>| {
            eprint!("{}", diag::uncaught("Uncaught", &e.to_string(), e.stack(), paths));
            1
        };
        result.map_err(|e| uncaught(&e))?;
        ctx.run_jobs().map_err(|e| uncaught(&e))?;
        let first = self.rejected.borrow().first().map(|(_, _, reason)| reason.get(ctx));
        if let Some(reason) = first {
            let (text, stack) = describe(ctx, &reason);
            eprint!("{}", diag::uncaught("Uncaught (in promise)", &text, stack.as_deref(), paths));
            return Err(1);
        }
        Ok(())
    }

    /// Runs the program's top level (`top`), then the loop until nothing is left; the exit code.
    pub fn run<'e>(&self, ctx: &Context<'e>, paths: &Paths, top: impl FnOnce() -> Result<Value<'e>, Exception<'e>>) -> i32 {
        let mut receive = self.receive.borrow_mut().take().expect("the loop runs once");
        let turns = async {
            self.settle(ctx, paths, top().map(drop))?;
            loop {
                self.run_timers(ctx, paths)?;
                if !self.poll(ctx, paths, &mut receive).await? {
                    return Ok(());
                }
                self.run_immediates(ctx, paths)?;
            }
        };
        match self.runtime().block_on(turns) {
            Ok(()) => 0,
            Err(code) => code,
        }
    }

    /// Step 1: the timers due when it begins.
    fn run_timers(&self, ctx: &Context<'_>, paths: &Paths) -> Result<(), i32> {
        let now = now_ms();
        loop {
            let Some(t) = self.timers.borrow_mut().due(now) else { return Ok(()) };
            let start = now_ms();
            if t.every.is_some() {
                self.timers.borrow_mut().running = Some((t.id, false));
            }
            let r = t.call.run(ctx);
            if let Some(every) = t.every {
                let mut timers = self.timers.borrow_mut();
                // An interval goes back in from when its callback began, unless it was cleared.
                if timers.running.take().is_some_and(|(_, cleared)| !cleared) {
                    timers.insert(due(start, every), t);
                }
            }
            self.settle(ctx, paths, r)?;
        }
    }

    /// Step 2: the operations finished; waits for one, or for the next timer, when no immediate
    /// is queued. False when nothing is left to wait for.
    async fn poll(&self, ctx: &Context<'_>, paths: &Paths, receive: &mut mpsc::UnboundedReceiver<Finished>) -> Result<bool, i32> {
        let next_timer = self.timers.borrow().queue.first_key_value().map(|((at, _), _)| crate::runtime::origin() + Duration::from_millis(*at));
        let immediates = !self.immediates.borrow().is_empty();
        let ops = !self.ops.borrow().is_empty();
        if !immediates && !ops && next_timer.is_none() {
            return Ok(false);
        }
        let mut next = match (immediates, next_timer) {
            (true, _) => receive.try_recv().ok(),
            (false, Some(at)) => tokio::time::timeout_at(at.into(), receive.recv()).await.ok().flatten(),
            (false, None) => receive.recv().await,
        };
        while let Some((id, result)) = next {
            let finish = self.ops.borrow_mut().remove(&id).expect("an operation in flight");
            self.settle(ctx, paths, finish(ctx, result))?;
            next = receive.try_recv().ok();
        }
        Ok(true)
    }

    /// Step 3: the immediates queued before it began.
    fn run_immediates(&self, ctx: &Context<'_>, paths: &Paths) -> Result<(), i32> {
        let Some(&last) = self.immediates.borrow().keys().next_back() else { return Ok(()) };
        loop {
            let first = self.immediates.borrow_mut().pop_first();
            let Some((id, call)) = first else { return Ok(()) };
            if id > last {
                self.immediates.borrow_mut().insert(id, call);
                return Ok(());
            }
            let r = call.run(ctx);
            self.settle(ctx, paths, r)?;
        }
    }
}

/// A rejection's reason as printed: its text and, for an error that was thrown, its stack (the
/// engine records the frames a throw unwinds: an error rejected without a throw has none).
fn describe(ctx: &Context<'_>, reason: &Value<'_>) -> (String, Option<String>) {
    let text = reason.to_string(ctx).unwrap_or_else(|_| "a value that cannot be printed".into());
    let stack = if reason.is_error() { reason.get(ctx, "stack").ok().and_then(|s| s.with_str(str::to_owned)) } else { None };
    (text, stack.filter(|s| s.lines().any(|l| l.trim_start().starts_with("at "))))
}
