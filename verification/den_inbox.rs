// Copyright 2026 Boxy (bboxy450) and contributors.
// SPDX-License-Identifier: LicenseRef-bboxy450-Software-License-1.0-Draft
// Project: bboxy450-singularity — https://github.com/bboxy450/bboxy450-singularity
// License: https://github.com/bboxy450/bboxy450-singularity/blob/main/LICENSE
// Credit copied/adapted/translated reuse accurately; independent inspiration credit requested.
// Policy: https://github.com/bboxy450/bboxy450-singularity/blob/main/ATTRIBUTION.md
// One reader. Multiple appends before a sample produce one change notification.
macro_rules! inbox {
    ($name:ident, $guard:expr) => {
        bbt_yarn::protocol! {
            pub mod $name {
                state {
                    subscribed: bool = false;
                    changed: bool = false;
                    emitted: bool = false;
                }
                events { Subscribe; Publish; Sample; Unsubscribe; }
                effects {}
                on Subscribe {
                    case baseline when true => {
                        set subscribed = true;
                        set changed = false;
                        set emitted = false;
                    }
                }
                on Publish {
                    case append when true => {
                        preserve subscribed;
                        set changed = true;
                        set emitted = false;
                    }
                }
                on Sample {
                    case notify when $guard => {
                        preserve subscribed;
                        set changed = false;
                        set emitted = true;
                    }
                    case quiet when !($guard) => {
                        preserve subscribed, changed;
                        set emitted = false;
                    }
                }
                on Unsubscribe {
                    case stop when true => {
                        set subscribed = false;
                        set changed = false;
                        set emitted = false;
                    }
                }
                #[invariant(id = "DENINBOX-001")]
                fn active_only() { !emitted || subscribed }
            }
        }
    };
}
inbox!(DenInbox, subscribed && changed);
inbox!(BrokenDenInbox, changed);
