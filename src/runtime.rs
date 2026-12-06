//! The program running: the engine with what tsun adds to it.
//!
//! The engine has the language and its builtins (`console`, `Math`, `JSON`, promises, typed
//! arrays, ...). tsun adds the timers (`setTimeout`, `setInterval`, `setImmediate` and their
//! clears), `queueMicrotask`, `performance.now()`, and the host's bridges, which the built-in
//! modules import (`host.rs`). Then the program's top level runs, and the event loop
//! (`event_loop.rs`) until nothing is left to do.

use std::io::Write;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Instant;

use tsundere_vm::{Context, Engine, ErrorKind, Program, Value};

use crate::diag::Paths;
use crate::event_loop::{self, Loop};
use crate::host::{self, Env};

/// When the process started: `performance.now()` counts from it.
static START: OnceLock<Instant> = OnceLock::new();

pub fn start_clock() {
    START.get_or_init(Instant::now);
}

/// When the process started: the origin of `performance.now()` and of the timers' clock.
pub fn origin() -> Instant {
    *START.get_or_init(Instant::now)
}

fn now_ms() -> f64 {
    origin().elapsed().as_secs_f64() * 1000.0
}

/// The native stack the program's JS may take (the thread tsun runs on has a bit more, `main.rs`).
pub const STACK_BUDGET: usize = 60 << 20;

/// Runs the program and ends the process with its exit code. `argv` is what the "tsun" module
/// gives as its `argv`: tsun's path, the program's file, its arguments.
pub fn run(program: &Program, argv: Vec<String>, paths: &Paths) -> ! {
    let engine = match Engine::new() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("error: {e}");
            exit(1)
        }
    };
    engine.set_stack_budget(STACK_BUDGET);
    let ctx = engine.context();
    let event_loop = Rc::new(Loop::default());
    {
        let event_loop = event_loop.clone();
        engine.on_rejection(move |ctx, promise, reason, handled| event_loop.on_rejection(ctx, promise, reason, handled));
    }
    let env = Rc::new(Env { event_loop: event_loop.clone(), argv });
    if let Err(e) = install(&ctx, &event_loop).and_then(|()| host::install(&ctx, &env)) {
        eprintln!("error: tsun could not set up the program's globals: {e:#}");
        exit(1)
    }
    // The engine is not dropped: the system frees its memory at once, where dropping it would
    // walk the heap.
    exit(event_loop.run(&ctx, paths, || ctx.run(program)))
}

/// Ends the process with `code`, the output flushed. Timers, operations and promise jobs left do
/// not run.
pub fn exit(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    std::process::exit(code);
}

/// A timer's id as JS gives it back to a clear: any other value clears nothing.
fn timer_id(id: Option<f64>) -> Option<u32> {
    id.filter(|id| *id >= 1.0 && *id <= u32::MAX as f64 && id.fract() == 0.0).map(|id| id as u32)
}

/// The globals tsun gives a program.
fn install<'e>(ctx: &Context<'e>, event_loop: &Rc<Loop>) -> Result<(), tsundere_vm::Exception<'e>> {
    let global = ctx.global();

    // setTimeout / setInterval (callback, ms, ...args): a number, which clearTimeout takes. The
    // delay is node's: 1 ms unless it is a number from 1 to 2^31 - 1.
    for (name, repeat) in [("setTimeout", false), ("setInterval", true)] {
        let event_loop = event_loop.clone();
        let f = ctx.function_untyped(name, 2, move |ctx, _this, args| {
            let func = args.first().cloned().unwrap_or_else(Value::undefined);
            if !func.is_function() {
                return Err(ctx.error(ErrorKind::Type, &format!("{name}: the callback is not a function")));
            }
            let ms = match args.get(1) {
                Some(v) if !v.is_undefined() => v.to_number(ctx).map_err(|e| e.into_value())?,
                _ => 1.0,
            };
            let rest = args.get(2..).unwrap_or_default();
            Ok(Value::from(event_loop.set_timer(ctx, &func, rest, event_loop::delay(ms), repeat) as f64))
        });
        global.set(ctx, name, f)?;
    }
    for name in ["clearTimeout", "clearInterval"] {
        let event_loop = event_loop.clone();
        let f = ctx.function(name, move |id: Option<f64>| {
            if let Some(id) = timer_id(id) {
                event_loop.clear_timer(id);
            }
        });
        global.set(ctx, name, f)?;
    }

    // setImmediate(callback, ...args): after the operations the loop is waiting for, before the
    // next timers.
    let set = event_loop.clone();
    let f = ctx.function_untyped("setImmediate", 1, move |ctx, _this, args| {
        let func = args.first().cloned().unwrap_or_else(Value::undefined);
        if !func.is_function() {
            return Err(ctx.error(ErrorKind::Type, "setImmediate: the callback is not a function"));
        }
        Ok(Value::from(set.set_immediate(ctx, &func, args.get(1..).unwrap_or_default()) as f64))
    });
    global.set(ctx, "setImmediate", f)?;
    let clear = event_loop.clone();
    let f = ctx.function("clearImmediate", move |id: Option<f64>| {
        if let Some(id) = timer_id(id) {
            clear.clear_immediate(id);
        }
    });
    global.set(ctx, "clearImmediate", f)?;

    // queueMicrotask(callback): a job after the ones waiting, as a promise reaction is; what the
    // callback throws is uncaught (not a rejection): `run_jobs` gives it back.
    let f = ctx.function_untyped("queueMicrotask", 1, move |ctx, _this, args| {
        let func = args.first().cloned().unwrap_or_else(Value::undefined);
        if !func.is_function() {
            return Err(ctx.error(ErrorKind::Type, "queueMicrotask: the callback is not a function"));
        }
        ctx.enqueue_job(&func, &[]).map_err(|e| e.into_value())?;
        Ok(Value::undefined())
    });
    global.set(ctx, "queueMicrotask", f)?;

    let performance = ctx.object();
    performance.set(ctx, "now", ctx.function("now", now_ms))?;
    global.set(ctx, "performance", performance)?;
    Ok(())
}
