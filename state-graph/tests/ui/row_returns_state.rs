use state_graph::machine;

machine! {
    name: M;
    refusals: "app.m";

    states { Idle, Sending { request: u64 } }
    inputs { Answer { request: u64 } }

    start: Idle;
    final: [Sending];

    transitions {
        Idle + Answer => Sending | refused(stale) by f;
        Sending + Answer => refused(busy);
    }
}

fn f(s: Idle, i: &Answer) -> Result<IdleAnswer, (Idle, IdleAnswerRefusal)> {
    let _ = (s, i);
    Ok(IdleAnswer::Sending(Sending { request: 1 }))
}

fn main() {}
