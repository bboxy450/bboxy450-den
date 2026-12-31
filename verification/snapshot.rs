// Electric Den https://github.com/bboxy450/bboxy450-den
// Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
macro_rules! snapshot {
    ($name:ident,$guard:expr) => {
        bbt_yarn::protocol! {
            pub mod $name {
                state {
                    saved: bool = false;
                    sealed: bool = false;
                    changed: bool = false;
                    bad: bool = false;
                }
                events { Save; Seal; Change; Inspect; }
                effects {}
                on Save {
                    case write when true => { set saved = true; preserve sealed, changed, bad; }
                }
                on Seal {
                    case finish when saved => { set sealed = true; preserve saved, changed, bad; }
                    case wait when !saved => { preserve saved, sealed, changed, bad; }
                }
                on Change {
                    case alter when true => { set changed = true; preserve saved, sealed, bad; }
                }
                on Inspect {
                    case read when $guard => { set bad = bad || !sealed || changed; preserve saved, sealed, changed; }
                    case refuse when !($guard) => { preserve saved, sealed, changed, bad; }
                }
                #[invariant(id = "EDEN-004")]
                fn complete_and_unchanged() { !bad }
            }
        }
    };
}
snapshot!(Snapshot, sealed && !changed);
snapshot!(BrokenSnapshot, saved);
