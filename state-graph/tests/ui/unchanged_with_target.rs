use state_graph::machine;

#[derive(Clone)]
pub struct Books;

machine! {
    name: M;
    refusals: "app.m";

    states { Showing, Gone }
    inputs { Refresh, Close }
    shared: Books;

    start: Showing;
    final: [Gone];

    transitions {
        Showing + Refresh => Gone | refused(r) | unchanged("why") by f;
        Gone + Refresh => unchanged("late");
        Showing + Close => Gone;
        Gone + Close => refused(done);
    }
}

fn f(_s: &Showing, _i: &Refresh, _b: &mut Books) -> Result<ShowingRefresh, ShowingRefreshRefusal> {
    Ok(ShowingRefresh::Showing(Showing))
}

fn main() {}
