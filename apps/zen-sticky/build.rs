fn main() {
    slint_build::compile("ui/app.slint").expect("Failed to compile Slint UI");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Zen Sticky");
        res.set("FileDescription", "Zen Sticky Desktop Widget");
        res.compile().expect("Failed to embed Windows resources");
    }
}
