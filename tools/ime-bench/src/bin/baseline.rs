//! Same harness without an engine: subtract its size and memory.

fn main() {
    ime_bench::print_memory("baseline");
    ime_bench::run("none\ta\ta", |input| vec![input.to_owned()]);
}
