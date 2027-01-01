import { api } from "./api";
import { attempt, showToast } from "./toast";

let busy = false;

/** Where the system needs a password for it. Everywhere else Rust has done it already. */
export async function installUpdate(version: string): Promise<void> {
  if (busy) return;
  busy = true;
  showToast(`Downloading version ${version}…`);
  const result = await attempt(api.installUpdate());
  busy = false;
  if (result?.kind === "failed") showToast(result.message);
  if (result?.kind === "installed") showToast(`Version ${version} is installed. It runs from the next start on.`);
}
