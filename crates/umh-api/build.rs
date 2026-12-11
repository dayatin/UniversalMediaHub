//! Build script to ensure embedded web asset directory exists before compiling rust-embed.

fn main() {
    // Relative path to apps/web/build from crates/umh-api
    let build_dir = std::path::Path::new("../../apps/web/build");
    if !build_dir.exists() {
        let _ = std::fs::create_dir_all(build_dir);
    }
    let index_file = build_dir.join("index.html");
    if !index_file.exists() {
        let fallback = r#"<!doctype html>
<html lang="en">
<head><meta charset="utf-8"><title>Universal Media Hub</title></head>
<body><h1>Universal Media Hub</h1><p>Embedded Web Assets</p></body>
</html>"#;
        let _ = std::fs::write(&index_file, fallback);
    }
    let robots_file = build_dir.join("robots.txt");
    if !robots_file.exists() {
        let _ = std::fs::write(
            &robots_file,
            "# allow crawling everything by default\nUser-agent: *\nDisallow:\n",
        );
    }
    println!("cargo:rerun-if-changed=../../apps/web/build");
}
