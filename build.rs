// Link to the versioned GTK 3 runtime shipped by desktop distributions.
// This keeps the build offline and doesn't require C headers or .pc files.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        return;
    }
    for lib in [
        "gtk-3.so.0",
        "gdk-3.so.0",
        "gdk_pixbuf-2.0.so.0",
        "gobject-2.0.so.0",
        "glib-2.0.so.0",
        "cairo.so.2",
        "pango-1.0.so.0",
        "pangocairo-1.0.so.0",
        "X11.so.6",
    ] {
        println!("cargo:rustc-link-arg=-l:lib{lib}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
