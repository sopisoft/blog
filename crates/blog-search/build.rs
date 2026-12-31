use std::env;

fn main() {
    println!("cargo:rerun-if-changed=vendor/vec1.c");
    let sqlite_include =
        env::var("DEP_SQLITE3_INCLUDE").expect("DEP_SQLITE3_INCLUDE must be set by libsqlite3-sys");
    let mut build = cc::Build::new();
    build
        .file("vendor/vec1.c")
        .include(sqlite_include)
        .define("VEC1_STATIC", None)
        .define("SQLITE_CORE", None)
        .define("NDEBUG", None)
        .opt_level(3)
        .warnings(false);
    build.compile("sqlite_vec1");
}
