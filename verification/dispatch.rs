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
