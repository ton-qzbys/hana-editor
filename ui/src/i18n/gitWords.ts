import { TH } from "./th";
import { EN } from "./en";
import { GIT_TH } from "./parts/git.th";
import { GIT_EN } from "./parts/git.en";

/** The words of the Git graph, added to the catalogs when the graph opens (its own chunk; first paint stays under its budget). */
Object.assign(TH, GIT_TH);
Object.assign(EN, GIT_EN);
