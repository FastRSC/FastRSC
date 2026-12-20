// The doors and gates the walker's step clicks open on a lab bot's walk (walker.ts StepDoors): those any player opens
// for good with a click (world/play/walkTo.ts FREE_DOORS, FREE_GATES), each gate with its size from the realm's data.

import {FREE_DOORS, FREE_GATES} from "../../../world/play/walkTo.ts";
import {scenery} from "../gamedata/index.ts";
import type {Realm} from "../lang/api.ts";
import type {StepDoors} from "./walker.ts";

export function labDoors(realm: Realm): StepDoors {
    return {
        walls: [...FREE_DOORS],
        gates: [...FREE_GATES].map((id) => {
            const d = scenery(id, realm);
            return {id, w: d.width, h: d.height};
        }),
    };
}
