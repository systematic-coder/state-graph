use state_graph_wiring::*;

#[derive(HoldsMachine)]
#[machine(id = u32)]
struct Room {
    title: String,
}

fn main() {}
