//! 40 machine types in one app, with chains and with readers of whole types. Built by
//! `tests/wiring/many_types.rs`, which times it.
use state_graph::NoShared;
use state_graph_wiring::*;

mod sw {
    state_graph::machine! {
        name: Sw;
        refusals: "many.sw";
        derive: Debug, Clone, PartialEq;
        states { Off, On }
        inputs { Flip }
        start: Off;
        final: [];
        transitions { Off + Flip => On; On + Flip => Off; }
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M0 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M0 {
    type Needs = Nothing;
    fn lives_while(&self, (): ()) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M1 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M1 {
    type Needs = Unique<M0>;
    fn lives_while(&self, _n: &M0) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M2 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M2 {
    type Needs = (Unique<M1>, Every<M1>);
    fn lives_while(&self, _n: (&M1, &Machines<M1>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M3 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M3 {
    type Needs = Unique<M2>;
    fn lives_while(&self, _n: &M2) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M4 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M4 {
    type Needs = (Unique<M3>, Every<M2>);
    fn lives_while(&self, _n: (&M3, &Machines<M2>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M5 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M5 {
    type Needs = Unique<M4>;
    fn lives_while(&self, _n: &M4) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M6 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M6 {
    type Needs = (Unique<M5>, Every<M3>);
    fn lives_while(&self, _n: (&M5, &Machines<M3>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M7 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M7 {
    type Needs = Unique<M6>;
    fn lives_while(&self, _n: &M6) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M8 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M8 {
    type Needs = (Unique<M7>, Every<M4>);
    fn lives_while(&self, _n: (&M7, &Machines<M4>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M9 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M9 {
    type Needs = Unique<M8>;
    fn lives_while(&self, _n: &M8) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M10 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M10 {
    type Needs = (Unique<M9>, Every<M5>);
    fn lives_while(&self, _n: (&M9, &Machines<M5>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M11 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M11 {
    type Needs = Unique<M10>;
    fn lives_while(&self, _n: &M10) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M12 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M12 {
    type Needs = (Unique<M11>, Every<M6>);
    fn lives_while(&self, _n: (&M11, &Machines<M6>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M13 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M13 {
    type Needs = Unique<M12>;
    fn lives_while(&self, _n: &M12) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M14 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M14 {
    type Needs = (Unique<M13>, Every<M7>);
    fn lives_while(&self, _n: (&M13, &Machines<M7>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M15 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M15 {
    type Needs = Unique<M14>;
    fn lives_while(&self, _n: &M14) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M16 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M16 {
    type Needs = (Unique<M15>, Every<M8>);
    fn lives_while(&self, _n: (&M15, &Machines<M8>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M17 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M17 {
    type Needs = Unique<M16>;
    fn lives_while(&self, _n: &M16) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M18 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M18 {
    type Needs = (Unique<M17>, Every<M9>);
    fn lives_while(&self, _n: (&M17, &Machines<M9>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M19 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M19 {
    type Needs = Unique<M18>;
    fn lives_while(&self, _n: &M18) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M20 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M20 {
    type Needs = (Unique<M19>, Every<M10>);
    fn lives_while(&self, _n: (&M19, &Machines<M10>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M21 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M21 {
    type Needs = Unique<M20>;
    fn lives_while(&self, _n: &M20) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M22 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M22 {
    type Needs = (Unique<M21>, Every<M11>);
    fn lives_while(&self, _n: (&M21, &Machines<M11>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M23 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M23 {
    type Needs = Unique<M22>;
    fn lives_while(&self, _n: &M22) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M24 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M24 {
    type Needs = (Unique<M23>, Every<M12>);
    fn lives_while(&self, _n: (&M23, &Machines<M12>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M25 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M25 {
    type Needs = Unique<M24>;
    fn lives_while(&self, _n: &M24) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M26 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M26 {
    type Needs = (Unique<M25>, Every<M13>);
    fn lives_while(&self, _n: (&M25, &Machines<M13>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M27 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M27 {
    type Needs = Unique<M26>;
    fn lives_while(&self, _n: &M26) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M28 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M28 {
    type Needs = (Unique<M27>, Every<M14>);
    fn lives_while(&self, _n: (&M27, &Machines<M14>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M29 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M29 {
    type Needs = Unique<M28>;
    fn lives_while(&self, _n: &M28) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M30 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M30 {
    type Needs = (Unique<M29>, Every<M15>);
    fn lives_while(&self, _n: (&M29, &Machines<M15>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M31 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M31 {
    type Needs = Unique<M30>;
    fn lives_while(&self, _n: &M30) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M32 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M32 {
    type Needs = (Unique<M31>, Every<M16>);
    fn lives_while(&self, _n: (&M31, &Machines<M16>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M33 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M33 {
    type Needs = Unique<M32>;
    fn lives_while(&self, _n: &M32) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M34 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M34 {
    type Needs = (Unique<M33>, Every<M17>);
    fn lives_while(&self, _n: (&M33, &Machines<M17>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M35 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M35 {
    type Needs = Unique<M34>;
    fn lives_while(&self, _n: &M34) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M36 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M36 {
    type Needs = (Unique<M35>, Every<M18>);
    fn lives_while(&self, _n: (&M35, &Machines<M18>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M37 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M37 {
    type Needs = Unique<M36>;
    fn lives_while(&self, _n: &M36) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M38 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M38 {
    type Needs = (Unique<M37>, Every<M19>);
    fn lives_while(&self, _n: (&M37, &Machines<M19>)) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Clone, HoldsMachine)]
#[machine(id = u32)]
pub struct M39 {
    machine: Locked<sw::Sw>,
}
impl Wired<App> for M39 {
    type Needs = Unique<M38>;
    fn lives_while(&self, _n: &M38) -> bool {
        true
    }
    type StartedBy = Outside;
    fn on_effect(&self, _: &u32, _: &mut Outbox<App, Self>, e: state_graph::NoEffect) {
        match e {}
    }
}

#[derive(Default, Clone, Wiring)]
pub struct App {
    m0: Machines<M0>,
    m1: Machines<M1>,
    m2: Machines<M2>,
    m3: Machines<M3>,
    m4: Machines<M4>,
    m5: Machines<M5>,
    m6: Machines<M6>,
    m7: Machines<M7>,
    m8: Machines<M8>,
    m9: Machines<M9>,
    m10: Machines<M10>,
    m11: Machines<M11>,
    m12: Machines<M12>,
    m13: Machines<M13>,
    m14: Machines<M14>,
    m15: Machines<M15>,
    m16: Machines<M16>,
    m17: Machines<M17>,
    m18: Machines<M18>,
    m19: Machines<M19>,
    m20: Machines<M20>,
    m21: Machines<M21>,
    m22: Machines<M22>,
    m23: Machines<M23>,
    m24: Machines<M24>,
    m25: Machines<M25>,
    m26: Machines<M26>,
    m27: Machines<M27>,
    m28: Machines<M28>,
    m29: Machines<M29>,
    m30: Machines<M30>,
    m31: Machines<M31>,
    m32: Machines<M32>,
    m33: Machines<M33>,
    m34: Machines<M34>,
    m35: Machines<M35>,
    m36: Machines<M36>,
    m37: Machines<M37>,
    m38: Machines<M38>,
    m39: Machines<M39>,
}

impl Door for App {
    type Facts = ();
    type Event = u32;
    type Out = ();
    fn door(out: &mut Outbox<App, Outside>, id: u32) {
        out.spawn::<M0>(id, sw::State::Off(sw::Off), NoShared, |machine| M0 {
            machine,
        });
        out.spawn::<M1>(id, sw::State::Off(sw::Off), NoShared, |machine| M1 {
            machine,
        });
        out.spawn::<M2>(id, sw::State::Off(sw::Off), NoShared, |machine| M2 {
            machine,
        });
        out.spawn::<M3>(id, sw::State::Off(sw::Off), NoShared, |machine| M3 {
            machine,
        });
        out.spawn::<M4>(id, sw::State::Off(sw::Off), NoShared, |machine| M4 {
            machine,
        });
        out.spawn::<M5>(id, sw::State::Off(sw::Off), NoShared, |machine| M5 {
            machine,
        });
        out.spawn::<M6>(id, sw::State::Off(sw::Off), NoShared, |machine| M6 {
            machine,
        });
        out.spawn::<M7>(id, sw::State::Off(sw::Off), NoShared, |machine| M7 {
            machine,
        });
        out.spawn::<M8>(id, sw::State::Off(sw::Off), NoShared, |machine| M8 {
            machine,
        });
        out.spawn::<M9>(id, sw::State::Off(sw::Off), NoShared, |machine| M9 {
            machine,
        });
        out.spawn::<M10>(id, sw::State::Off(sw::Off), NoShared, |machine| M10 {
            machine,
        });
        out.spawn::<M11>(id, sw::State::Off(sw::Off), NoShared, |machine| M11 {
            machine,
        });
        out.spawn::<M12>(id, sw::State::Off(sw::Off), NoShared, |machine| M12 {
            machine,
        });
        out.spawn::<M13>(id, sw::State::Off(sw::Off), NoShared, |machine| M13 {
            machine,
        });
        out.spawn::<M14>(id, sw::State::Off(sw::Off), NoShared, |machine| M14 {
            machine,
        });
        out.spawn::<M15>(id, sw::State::Off(sw::Off), NoShared, |machine| M15 {
            machine,
        });
        out.spawn::<M16>(id, sw::State::Off(sw::Off), NoShared, |machine| M16 {
            machine,
        });
        out.spawn::<M17>(id, sw::State::Off(sw::Off), NoShared, |machine| M17 {
            machine,
        });
        out.spawn::<M18>(id, sw::State::Off(sw::Off), NoShared, |machine| M18 {
            machine,
        });
        out.spawn::<M19>(id, sw::State::Off(sw::Off), NoShared, |machine| M19 {
            machine,
        });
        out.spawn::<M20>(id, sw::State::Off(sw::Off), NoShared, |machine| M20 {
            machine,
        });
        out.spawn::<M21>(id, sw::State::Off(sw::Off), NoShared, |machine| M21 {
            machine,
        });
        out.spawn::<M22>(id, sw::State::Off(sw::Off), NoShared, |machine| M22 {
            machine,
        });
        out.spawn::<M23>(id, sw::State::Off(sw::Off), NoShared, |machine| M23 {
            machine,
        });
        out.spawn::<M24>(id, sw::State::Off(sw::Off), NoShared, |machine| M24 {
            machine,
        });
        out.spawn::<M25>(id, sw::State::Off(sw::Off), NoShared, |machine| M25 {
            machine,
        });
        out.spawn::<M26>(id, sw::State::Off(sw::Off), NoShared, |machine| M26 {
            machine,
        });
        out.spawn::<M27>(id, sw::State::Off(sw::Off), NoShared, |machine| M27 {
            machine,
        });
        out.spawn::<M28>(id, sw::State::Off(sw::Off), NoShared, |machine| M28 {
            machine,
        });
        out.spawn::<M29>(id, sw::State::Off(sw::Off), NoShared, |machine| M29 {
            machine,
        });
        out.spawn::<M30>(id, sw::State::Off(sw::Off), NoShared, |machine| M30 {
            machine,
        });
        out.spawn::<M31>(id, sw::State::Off(sw::Off), NoShared, |machine| M31 {
            machine,
        });
        out.spawn::<M32>(id, sw::State::Off(sw::Off), NoShared, |machine| M32 {
            machine,
        });
        out.spawn::<M33>(id, sw::State::Off(sw::Off), NoShared, |machine| M33 {
            machine,
        });
        out.spawn::<M34>(id, sw::State::Off(sw::Off), NoShared, |machine| M34 {
            machine,
        });
        out.spawn::<M35>(id, sw::State::Off(sw::Off), NoShared, |machine| M35 {
            machine,
        });
        out.spawn::<M36>(id, sw::State::Off(sw::Off), NoShared, |machine| M36 {
            machine,
        });
        out.spawn::<M37>(id, sw::State::Off(sw::Off), NoShared, |machine| M37 {
            machine,
        });
        out.spawn::<M38>(id, sw::State::Off(sw::Off), NoShared, |machine| M38 {
            machine,
        });
        out.spawn::<M39>(id, sw::State::Off(sw::Off), NoShared, |machine| M39 {
            machine,
        });
    }
}
pub fn run() -> usize {
    let mut p = Program::<App>::new();
    let r = p.send(&(), 1);
    r.added::<M0>().len()
}
