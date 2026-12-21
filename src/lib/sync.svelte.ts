// Sync state shared by the header and the Settings tab.
// Syncs at start, when the app comes back to the foreground, and with the Sync button.
import { syncNow, type FirstSync, type SyncOutcome } from "$lib/api";
import { locale, t } from "$lib/i18n";

class Sync {
  /** A server address and token are saved (Settings › Sync). */
  enabled = $state(false);
  running = $state(false);
  /** Short status for the header: "Synced 14:02", "Sync failed", ... */
  label = $state("");
  error = $state("");
  /** First sync while both sides hold data: Settings asks what to do. */
  needsChoice = $state<number | null>(null);
  conflicts = $state(0);
  /** Bumped whenever received data changed this device, so open screens reload. */
  dataVersion = $state(0);
  last: SyncOutcome | null = $state(null);
  private lastAuto = 0;

  async run(first: FirstSync | null = null, auto = false) {
    if (!this.enabled || this.running) return;
    // Automatic syncs at most every 30 s (switching apps back and forth).
    if (auto && Date.now() - this.lastAuto < 30_000) return;
    this.lastAuto = Date.now();
    this.running = true;
    this.label = t.sync.syncing;
    try {
      const out = await syncNow(first);
      this.last = out;
      this.error = "";
      if (out.result === "needs_choice") {
        this.needsChoice = out.server_records;
        this.label = t.sync.choose;
      } else if (out.result === "done") {
        this.needsChoice = null;
        this.conflicts += out.conflicts;
        if (out.received > 0) this.dataVersion++;
        const time = new Date().toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
        this.label = t.sync.synced(time);
      }
    } catch (e) {
      this.error = String(e);
      // Not configured yet: stay quiet in the header.
      this.label = (this.error.includes("Sync settings first") || this.error.includes("saisir d'abord l'adresse")) ? "" : t.sync.failed;
    } finally {
      this.running = false;
    }
  }
}

export const sync = new Sync();
