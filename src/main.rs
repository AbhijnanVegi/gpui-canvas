#[cfg(not(target_family = "wasm"))]
fn main() {
    gpui_canvas::run_native();
}

#[cfg(target_family = "wasm")]
fn main() {}
