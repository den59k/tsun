//! `host:process`: what the "tsun" module (`src/js/tsun.ts`) and node:path read of the process.

use std::rc::Rc;

use tsundere_vm::{List, Throw, make};

use super::{Env, Sink};

pub fn define<S: Sink>(s: &mut S, env: &Rc<Env>) {
    let argv = env.argv.clone();
    // tsun's path, the program's file, then its arguments.
    s.function("argv", move || argv.iter().cloned().collect::<List<String>>());
    // The environment as an object of strings (a name or a value that is not Unicode is
    // read with U+FFFD in its place).
    s.function("env", || {
        make(|ctx| {
            let o = ctx.object();
            for (k, v) in std::env::vars_os() {
                if let Ok(v) = ctx.string(&v.to_string_lossy()) {
                    let _ = o.define(ctx, k.to_string_lossy().as_ref(), v);
                }
            }
            o
        })
    });
    s.function("cwd", || -> Result<String, Throw> {
        let dir = std::env::current_dir().map_err(|e| Throw::error(format!("cwd: {e}")))?;
        Ok(dir.to_string_lossy().into_owned())
    });
    // Ends the process at once with the code (0 when it is missing; a number cut to an integer).
    s.function("exit", |code: Option<f64>| -> () {
        crate::runtime::exit(code.filter(|c| c.is_finite()).map_or(0, |c| c as i32));
    });
    // node's names: win32, linux, darwin, ...
    s.function("platform", || platform().to_string());
}

/// The system as node names it (`process.platform`).
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        other => other,
    }
}
