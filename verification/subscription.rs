// Electric Den https://github.com/bboxy450/bboxy450-den
// Keep credit attached https://github.com/bboxy450/bboxy450-den/blob/main/ATTRIBUTION.md
// One run, one subscription, one event ID. A nonmatch owns the ID too.
macro_rules! subscription {
    ($name:ident,$guard:expr) => {
        bbt_yarn::protocol! {
            pub mod $name {
                state {
                    stored: bool = false;
                    matched: bool = false;
                    fired: bool = false;
                    stopped: bool = false;
                    violation: bool = false;
                }
                events { Match; Miss; Schedule; Stop; }
                effects {}
                on Match {
                    case store when !stored && !stopped => {
                        set stored = true;
                        set matched = true;
                        preserve fired, stopped, violation;
                    }
                    case ignore when stored || stopped => { preserve stored, matched, fired, stopped, violation; }
                }
                on Miss {
                    case store when !stored && !stopped => {
                        set stored = true;
                        preserve matched, fired, stopped, violation;
                    }
                    case ignore when stored || stopped => { preserve stored, matched, fired, stopped, violation; }
                }
                on Schedule {
                    case start when $guard => {
                        set violation = violation || !matched || fired || stopped;
                        set fired = true;
                        preserve stored, matched, stopped;
                    }
                    case wait when !($guard) => { preserve stored, matched, fired, stopped, violation; }
                }
                on Stop {
                    case drain when true => {
                        set stopped = true;
                        preserve stored, matched, fired, violation;
                    }
                }
                #[invariant(id = "EDEN-002")]
                fn matching_once() { !violation }
            }
        }
    };
}
subscription!(Subscription, matched && !fired && !stopped);
subscription!(BrokenSubscription, stored && !stopped);
