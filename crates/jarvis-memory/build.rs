fn main() {
    // Migrations are embedded at compile time, so a new one must trigger a build.
    println!("cargo:rerun-if-changed=migrations");
}
