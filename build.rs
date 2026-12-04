fn main() {
    let ui = if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        "ui/main.slint"
    } else {
        "ui/poc.slint"
    };
    slint_build::compile(ui).expect("failed to compile the MindsKiBoard UI");
}
