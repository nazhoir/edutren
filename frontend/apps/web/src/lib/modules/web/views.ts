import type { ModuleUi } from "../types";
import { blog } from "./blog";
import { cbt } from "./cbt";
import { elearning } from "./elearning";
import { library } from "./library";
import { website } from "./website";

export const WEB_MODULES: ModuleUi[] = [website, blog, elearning, cbt, library];
