use state_graph::machine;

machine! {
    name: Compose;
    refusals: "app.compose";

    states { Editing, Sent }
    inputs { Edit, Done }

    start: Editing;
    final: [Sent];

    transitions {
        Editing + Edit => Editing by rows::edit;
        Editing + Done => Sent;
        Sent + [Edit, Done] => refused(done);
    }
}

fn main() {}
