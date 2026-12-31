// Electric Den https://github.com/bboxy450/bboxy450-den
// Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
macro_rules! dispatch {
 ($name:ident,$guard:expr) => {
 bbt_yarn::protocol! {
 pub mod $name {
 state { valid: bool = false; started: bool = false; detached: bool = false; }
 events { Validate; Launch; Detach; }
 effects {}
 on Validate {
 case ok when true => { set valid = true; preserve started, detached; }
 }
 on Launch {
 case run when $guard => { set started = true; preserve valid, detached; }
 case reject when !($guard) => { preserve valid, started, detached; }
 }
 on Detach {
 case leave when true => { set detached = true; preserve valid, started; }
 }
 #[invariant(id = "EDEN-001")]
 fn preflight() { !started || valid }
 }
 }
 };
}
dispatch!(Dispatch, valid);
dispatch!(BrokenDispatch, valid || detached);

// One producer and one reader. The first terminal answer wins.
macro_rules! handoff {
    ($name:ident,$guard:expr) => {
        bbt_yarn::protocol! {
            pub mod $name {
                state { finished: bool = false; checked: bool = false; launched: bool = false; }
                events { Valid; Invalid; Start; }
                effects {}
                on Valid {
                    case accept when !finished => { set finished = true; set checked = true; preserve launched; }
                    case duplicate when finished => { preserve finished, checked, launched; }
                }
                on Invalid {
                    case reject when true => { set finished = true; preserve checked, launched; }
                }
                on Start {
                    case launch when $guard => { set launched = true; preserve finished, checked; }
                    case skip when !($guard) => { preserve finished, checked, launched; }
                }
                #[invariant(id = "EDEN-003")]
                fn checked_input() { !launched || checked }
            }
        }
    };
}
handoff!(Handoff, checked);
handoff!(BrokenHandoff, finished);
