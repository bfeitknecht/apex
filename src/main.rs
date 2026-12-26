#[cfg(target_arch = "wasm32")]
fn main() {
    apex::frontends::browser::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    apex::frontends::native::run()
}
