use state_graph_wiring::*;

mod hall_machine {
    state_graph::machine! {
        name: Hall;
        refusals: "errors.hall";
        derive: Debug, Clone, PartialEq;

        states { Open, Shut }
        inputs { Close }
        start: Open;
        final: [Shut];

        transitions {
            Open + Close => Shut;
            Shut + Close => unchanged("already shut");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct HallId(u32);

#[derive(HoldsMachine)]
#[machine(id = HallId)]
struct Hall {
    machine: Locked<hall_machine::Hall>,
}

impl Door for App {
    type Facts = ();
    type Event = ();
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, (): ()) {
        let _ = out;
    }
}

impl Wired<App> for Hall {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _id: &HallId, _out: &mut Outbox<App, Self>, effect: state_graph::NoEffect) {
        match effect {}
    }
}

#[derive(Default, Wiring)]
struct App {
    halls: Machines<Hall>,
    open: Computed<OpenCount>,
    closable: Computed<Closable>,
}

struct OpenCount;
impl Compute<App> for OpenCount {
    type Reads = Computed<Closable>;
    type Out = usize;
    fn compute(_: &usize) -> usize {
        0
    }
}

struct Closable;
impl Compute<App> for Closable {
    type Reads = Computed<OpenCount>;
    type Out = usize;
    fn compute(_: &usize) -> usize {
        0
    }
}

fn main() {}
