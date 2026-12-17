use state_graph::machine;

#[derive(Clone, Debug, PartialEq)]
pub struct Saw;

machine! {
    name: Gate;
    refusals: "app.gate";
    derive: Debug, Clone, PartialEq;

    states { Open, Shut }
    inputs { Reopen, Lock, Note, Refresh }
        reactions { saw -> Saw; }

    start: Open;
    final: [];

    transitions {
        Open + Reopen => unchanged("already open") no_effects("nothing happens");
        Open + Lock => Shut;
        Open + Note => Open;
        Open + Refresh => Open;
        Shut + [Reopen, Lock, Note, Refresh] => Open;
    }
}

fn saw(_c: &Change<'_>) -> Vec<Saw> {
    vec![]
}

fn main() {}
