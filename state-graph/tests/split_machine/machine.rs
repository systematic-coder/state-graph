use super::rows;
use state_graph::machine;

machine! {
    name: Compose;
    refusals: "app.compose";
    derive: Debug, Clone, PartialEq;

    states { Editing { text: String }, Sending { text: String }, Sent }
    inputs { Edit { text: String }, Send, Done }

    start: Editing;
    final: [Sent];

    transitions {
        Editing + Edit => Editing by rows::edit;
        Editing + Send => Sending | refused(empty) by rows::send;
        Editing + Done => refused(unsent);
        [Sending, Sent] + [Edit, Send] => refused(busy);
        Sending + Done => Sent;
        Sent + Done => unchanged("already sent");
    }
}
