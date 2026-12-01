// `embed_migrations!` reads the migrations directory at compile time; without
// this, adding a migration wouldn't trigger a rebuild.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
