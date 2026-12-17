use state_graph_wiring::*;

#[derive(Wiring)]
struct App<T> {
    note: Option<T>,
}

fn main() {}
