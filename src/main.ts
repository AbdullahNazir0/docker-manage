import "@fontsource/manrope/400.css";
import "@fontsource/manrope/500.css";
import "@fontsource/manrope/600.css";
import "@fontsource/manrope/700.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";

type AuthStatus = {
  pinSet: boolean;
  unlocked: boolean;
  dockerAvailable: boolean;
  projectsConfigured: boolean;
  onboardingStep: "create_pin" | "unlock" | "projects_folder" | "ready" | string;
};

type Project = {
  id: string;
  name: string;
  path: string;
  composeFile: string;
  running: boolean;
  statusLabel: string;
  busy: boolean;
};

type ScanSettings = {
  projectsRoot: string | null;
  scanDepth: number;
};

let appWindow: Window;

const els = {
  screenBoot: document.querySelector<HTMLElement>("#screen-boot")!,
  screenLock: document.querySelector<HTMLElement>("#screen-lock")!,
  screenSetup: document.querySelector<HTMLElement>("#screen-setup")!,
  screenApp: document.querySelector<HTMLElement>("#screen-app")!,
  lockStep: document.querySelector<HTMLElement>("#lock-step")!,
  lockLead: document.querySelector<HTMLElement>("#lock-lead")!,
  lockHint: document.querySelector<HTMLElement>("#lock-hint")!,
  lockError: document.querySelector<HTMLElement>("#lock-error")!,
  lockActions: document.querySelector<HTMLElement>("#lock-actions")!,
  lockForm: document.querySelector<HTMLFormElement>("#lock-form")!,
  lockSubmit: document.querySelector<HTMLButtonElement>("#lock-submit")!,
  pinInput: document.querySelector<HTMLInputElement>("#pin-input")!,
  pinConfirm: document.querySelector<HTMLInputElement>("#pin-confirm")!,
  pinDisplay: document.querySelector<HTMLElement>("#pin-display")!,
  setupForm: document.querySelector<HTMLFormElement>("#setup-form")!,
  setupPath: document.querySelector<HTMLInputElement>("#setup-path")!,
  setupDepth: document.querySelector<HTMLInputElement>("#setup-depth")!,
  setupError: document.querySelector<HTMLElement>("#setup-error")!,
  projectList: document.querySelector<HTMLElement>("#project-list")!,
  emptyState: document.querySelector<HTMLElement>("#empty-state")!,
  emptyCopy: document.querySelector<HTMLElement>("#empty-copy")!,
  projectSummary: document.querySelector<HTMLElement>("#project-summary")!,
  dockerBanner: document.querySelector<HTMLElement>("#docker-banner")!,
  modalRoot: document.querySelector<HTMLElement>("#modal-root")!,
  changePinForm: document.querySelector<HTMLFormElement>("#change-pin-form")!,
  changePinError: document.querySelector<HTMLElement>("#change-pin-error")!,
  scanModalRoot: document.querySelector<HTMLElement>("#scan-modal-root")!,
  scanForm: document.querySelector<HTMLFormElement>("#scan-form")!,
  scanPath: document.querySelector<HTMLInputElement>("#scan-path")!,
  scanDepth: document.querySelector<HTMLInputElement>("#scan-depth")!,
  scanError: document.querySelector<HTMLElement>("#scan-error")!,
  toastHost: document.querySelector<HTMLElement>("#toast-host")!,
  menubar: document.querySelector<HTMLElement>("#menubar")!,
};

let creatingPin = false;
let projects: Project[] = [];
let busyIds = new Set<string>();
let dockerAvailable = true;
let scanSettings: ScanSettings = { projectsRoot: null, scanDepth: 1 };
let auth: AuthStatus | null = null;

function showScreen(name: "boot" | "lock" | "setup" | "app") {
  els.screenBoot.hidden = name !== "boot";
  els.screenLock.hidden = name !== "lock";
  els.screenSetup.hidden = name !== "setup";
  els.screenApp.hidden = name !== "app";
  // Menus only after onboarding is complete
  els.menubar.style.visibility = name === "app" ? "visible" : "hidden";
}

function digitsOnly(value: string): string {
  return value.replace(/\D/g, "").slice(0, 6);
}

function updatePinDots(value: string) {
  const spans = els.pinDisplay.querySelectorAll("span");
  spans.forEach((span, index) => {
    span.classList.toggle("filled", index < value.length);
  });
}

function setLockError(message: string | null) {
  if (!message) {
    els.lockError.hidden = true;
    els.lockError.textContent = "";
    return;
  }
  els.lockError.hidden = false;
  els.lockError.textContent = message;
}

function toast(message: string, kind: "ok" | "error" = "ok") {
  const node = document.createElement("div");
  node.className = `toast ${kind}`;
  node.textContent = message;
  els.toastHost.appendChild(node);
  window.setTimeout(() => node.remove(), 3200);
}

function closeMenus() {
  document.querySelectorAll(".menu.open").forEach((menu) => {
    menu.classList.remove("open");
    const panel = menu.querySelector<HTMLElement>(".menu-panel");
    if (panel) panel.hidden = true;
  });
}

function setPinModalOpen(openModal: boolean) {
  els.modalRoot.hidden = !openModal;
  if (openModal) {
    closeMenus();
    els.changePinError.hidden = true;
    els.changePinForm.reset();
    els.changePinForm.querySelector<HTMLInputElement>("input[name='current']")?.focus();
  }
}

function closeScanModal() {
  els.scanModalRoot.hidden = true;
  els.scanError.hidden = true;
}

async function openScanModal() {
  if (!auth?.unlocked) {
    toast("Unlock with your PIN first", "error");
    return;
  }
  closeMenus();
  try {
    scanSettings = await invoke<ScanSettings>("get_scan_settings");
  } catch (error) {
    toast(String(error), "error");
    return;
  }
  els.scanPath.value = scanSettings.projectsRoot ?? "";
  els.scanDepth.value = String(scanSettings.scanDepth || 1);
  els.scanError.hidden = true;
  els.scanModalRoot.hidden = false;
}

async function chooseFolder(target: HTMLInputElement) {
  const selected = await open({
    directory: true,
    multiple: false,
    title: "Select your projects folder",
  });
  if (!selected || Array.isArray(selected)) return;
  target.value = selected;
}

function parseDepth(raw: string): number {
  const depth = Number.parseInt(raw, 10);
  if (!Number.isFinite(depth) || depth < 1 || depth > 6) {
    throw new Error("Scan depth must be between 1 and 6");
  }
  return depth;
}

async function ensureUnlocked(): Promise<AuthStatus> {
  const status = await invoke<AuthStatus>("get_auth_status");
  auth = status;
  if (!status.unlocked) {
    throw new Error("App is locked. Unlock with your PIN first.");
  }
  return status;
}

async function saveScanSettings(path: string, depth: number) {
  if (!path) {
    throw new Error("Choose a projects folder");
  }
  await ensureUnlocked();
  scanSettings = await invoke<ScanSettings>("set_scan_settings", {
    projectsRoot: path,
    scanDepth: depth,
  });
}

async function applyAuth(status: AuthStatus) {
  auth = status;
  dockerAvailable = status.dockerAvailable;
  els.dockerBanner.hidden = dockerAvailable;

  switch (status.onboardingStep) {
    case "create_pin": {
      creatingPin = true;
      showScreen("lock");
      els.lockStep.hidden = false;
      els.lockStep.textContent = "Step 1 of 2 · Security";
      els.lockLead.textContent = "Create a 6-digit PIN";
      els.lockHint.textContent = "You will enter this PIN every time Dockgate opens";
      els.lockActions.hidden = false;
      els.pinConfirm.required = true;
      els.lockSubmit.textContent = "Create PIN & continue";
      els.pinInput.value = "";
      els.pinConfirm.value = "";
      updatePinDots("");
      setLockError(null);
      els.pinInput.focus();
      return;
    }
    case "unlock": {
      creatingPin = false;
      showScreen("lock");
      els.lockStep.hidden = true;
      els.lockLead.textContent = "Enter your 6-digit PIN";
      els.lockHint.textContent = "Digits only";
      els.lockActions.hidden = true;
      els.pinConfirm.required = false;
      els.pinInput.value = "";
      updatePinDots("");
      setLockError(null);
      els.pinInput.focus();
      return;
    }
    case "projects_folder": {
      creatingPin = false;
      showScreen("setup");
      els.setupDepth.value = String(scanSettings.scanDepth || 1);
      if (!els.setupPath.value) {
        els.setupPath.value = "";
      }
      els.setupError.hidden = true;
      return;
    }
    case "ready":
    default: {
      creatingPin = false;
      showScreen("app");
      await loadProjects();
    }
  }
}

async function refreshAuth() {
  const status = await invoke<AuthStatus>("get_auth_status");
  await applyAuth(status);
}

async function loadProjects() {
  try {
    await ensureUnlocked();
    scanSettings = await invoke<ScanSettings>("get_scan_settings");
    const list = await invoke<Project[]>("list_projects");
    projects = list.map((p) => ({
      ...p,
      busy: busyIds.has(p.id),
    }));
    renderProjects();
  } catch (error) {
    toast(String(error), "error");
    await refreshAuth();
  }
}

function renderProjects() {
  const runningCount = projects.filter((p) => p.running).length;
  const rootLabel = scanSettings.projectsRoot
    ? ` · depth ${scanSettings.scanDepth}`
    : "";
  els.projectSummary.textContent =
    projects.length === 0
      ? `No projects found${rootLabel}`
      : `${projects.length} project${projects.length === 1 ? "" : "s"} · ${runningCount} running${rootLabel}`;

  els.emptyState.hidden = projects.length > 0;
  els.projectList.hidden = projects.length === 0;
  els.emptyCopy.textContent = scanSettings.projectsRoot
    ? `Nothing with a compose file showed up under ${scanSettings.projectsRoot} at depth ${scanSettings.scanDepth}.`
    : "Choose a projects folder to begin.";
  els.projectList.innerHTML = "";

  for (const project of projects) {
    const row = document.createElement("div");
    row.className = `project-row${project.busy ? " busy" : ""}`;
    row.setAttribute("role", "listitem");
    row.dataset.id = project.id;

    row.innerHTML = `
      <div class="project-meta">
        <h3 class="project-name"></h3>
        <p class="project-path"></p>
      </div>
      <div class="project-side">
        <div class="status-pill ${project.running ? "running" : "stopped"}">
          <span class="status-dot"></span>
          <span class="status-text"></span>
        </div>
        <div class="row-actions">
          <label class="switch" title="${project.running ? "Stop stack" : "Start stack"}">
            <input type="checkbox" ${project.running ? "checked" : ""} ${project.busy || !dockerAvailable ? "disabled" : ""} />
            <span class="switch-track"><span class="switch-thumb"></span></span>
          </label>
        </div>
      </div>
    `;

    row.querySelector<HTMLElement>(".project-name")!.textContent = project.name;
    row.querySelector<HTMLElement>(".project-path")!.textContent =
      `${project.path} · ${project.composeFile}`;
    row.querySelector<HTMLElement>(".status-text")!.textContent = project.busy
      ? project.running
        ? "Stopping…"
        : "Starting…"
      : project.statusLabel;

    const toggle = row.querySelector<HTMLInputElement>("input[type='checkbox']")!;
    toggle.addEventListener("change", () => {
      void toggleProject(project.id, toggle.checked);
    });

    els.projectList.appendChild(row);
  }
}

async function toggleProject(id: string, shouldRun: boolean) {
  if (busyIds.has(id)) return;
  busyIds.add(id);
  const current = projects.find((p) => p.id === id);
  if (current) current.busy = true;
  renderProjects();

  try {
    const updated = shouldRun
      ? await invoke<Project>("start_project", { id })
      : await invoke<Project>("stop_project", { id });
    await loadProjects();
    toast(shouldRun ? `${updated.name} started` : `${updated.name} stopped`);
  } catch (error) {
    toast(String(error), "error");
    await loadProjects();
  } finally {
    busyIds.delete(id);
    renderProjects();
  }
}

async function lockApp() {
  closeMenus();
  closeScanModal();
  setPinModalOpen(false);
  const status = await invoke<AuthStatus>("lock");
  projects = [];
  els.pinInput.value = "";
  updatePinDots("");
  setLockError(null);
  await applyAuth(status);
}

function wireTitlebar() {
  appWindow = getCurrentWindow();

  document.querySelector("#btn-minimize")!.addEventListener("click", () => {
    void appWindow.minimize();
  });
  document.querySelector("#btn-maximize")!.addEventListener("click", async () => {
    if (await appWindow.isMaximized()) {
      await appWindow.unmaximize();
    } else {
      await appWindow.maximize();
    }
  });
  document.querySelector("#btn-close")!.addEventListener("click", () => {
    void appWindow.close();
  });

  document.querySelectorAll<HTMLButtonElement>(".menu-trigger").forEach((trigger) => {
    trigger.addEventListener("click", (event) => {
      event.stopPropagation();
      const menu = trigger.closest(".menu");
      if (!menu) return;
      const alreadyOpen = menu.classList.contains("open");
      closeMenus();
      if (!alreadyOpen) {
        menu.classList.add("open");
        const panel = menu.querySelector<HTMLElement>(".menu-panel");
        if (panel) panel.hidden = false;
      }
    });
  });

  document.addEventListener("click", () => closeMenus());
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      closeMenus();
      setPinModalOpen(false);
      closeScanModal();
    }
  });

  document.querySelectorAll<HTMLButtonElement>("[data-action]").forEach((button) => {
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      const action = button.dataset.action;
      closeMenus();
      switch (action) {
        case "scan-settings":
          void openScanModal();
          break;
        case "refresh":
          void loadProjects().then(() => toast("Rescanned projects"));
          break;
        case "lock":
          void lockApp();
          break;
        case "quit":
          void appWindow.close();
          break;
        case "change-pin":
          setPinModalOpen(true);
          break;
        case "about":
          toast("Dockgate — scan a projects folder and switch compose stacks");
          break;
      }
    });
  });
}

function wireLock() {
  els.pinInput.addEventListener("input", () => {
    els.pinInput.value = digitsOnly(els.pinInput.value);
    updatePinDots(els.pinInput.value);
    setLockError(null);

    if (!creatingPin && els.pinInput.value.length === 6) {
      void submitUnlock();
    }
  });

  els.pinConfirm.addEventListener("input", () => {
    els.pinConfirm.value = digitsOnly(els.pinConfirm.value);
  });

  els.lockForm.addEventListener("submit", (event) => {
    event.preventDefault();
    if (creatingPin) {
      void submitCreatePin();
    } else {
      void submitUnlock();
    }
  });
}

async function submitCreatePin() {
  const pin = els.pinInput.value;
  const confirm = els.pinConfirm.value;
  setLockError(null);

  if (pin.length !== 6) {
    setLockError("Enter a 6-digit PIN");
    return;
  }
  if (confirm.length !== 6) {
    setLockError("Confirm your 6-digit PIN");
    return;
  }
  if (pin !== confirm) {
    setLockError("PINs do not match");
    return;
  }

  try {
    const status = await invoke<AuthStatus>("setup_pin", { pin, confirm });
    els.pinInput.value = "";
    els.pinConfirm.value = "";
    updatePinDots("");
    toast("PIN created");
    await applyAuth(status);
  } catch (error) {
    setLockError(String(error));
  }
}

async function submitUnlock() {
  const pin = els.pinInput.value;
  if (pin.length !== 6) {
    setLockError("Enter all 6 digits");
    return;
  }
  setLockError(null);
  try {
    const status = await invoke<AuthStatus>("unlock", { pin });
    els.pinInput.value = "";
    updatePinDots("");
    await applyAuth(status);
  } catch (error) {
    setLockError(String(error));
    els.pinInput.value = "";
    updatePinDots("");
    els.pinInput.focus();
  }
}

function wireApp() {
  document.querySelector("#btn-refresh")!.addEventListener("click", () => {
    void loadProjects().then(() => toast("Rescanned projects"));
  });
  document.querySelector("#btn-settings")!.addEventListener("click", () => {
    void openScanModal();
  });
  document.querySelector("#btn-settings-empty")!.addEventListener("click", () => {
    void openScanModal();
  });
  document.querySelector("#btn-browse-setup")!.addEventListener("click", () => {
    void chooseFolder(els.setupPath);
  });
  document.querySelector("#btn-browse-scan")!.addEventListener("click", () => {
    void chooseFolder(els.scanPath);
  });

  els.setupForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    els.setupError.hidden = true;
    try {
      const depth = parseDepth(els.setupDepth.value);
      await saveScanSettings(els.setupPath.value.trim(), depth);
      toast(`Found projects at depth ${depth}`);
      await refreshAuth();
    } catch (error) {
      els.setupError.hidden = false;
      els.setupError.textContent = String(error);
    }
  });

  els.scanForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    els.scanError.hidden = true;
    try {
      const depth = parseDepth(els.scanDepth.value);
      await saveScanSettings(els.scanPath.value.trim(), depth);
      closeScanModal();
      await refreshAuth();
      toast(`Found ${projects.length} project${projects.length === 1 ? "" : "s"}`);
    } catch (error) {
      els.scanError.hidden = false;
      els.scanError.textContent = String(error);
    }
  });

  els.modalRoot.querySelectorAll("[data-close-modal]").forEach((node) => {
    node.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      setPinModalOpen(false);
    });
  });

  els.scanModalRoot.querySelectorAll("[data-close-scan-modal]").forEach((node) => {
    node.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      closeScanModal();
    });
  });

  els.changePinForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const data = new FormData(els.changePinForm);
    const currentPin = digitsOnly(String(data.get("current") ?? ""));
    const newPin = digitsOnly(String(data.get("next") ?? ""));
    const confirm = digitsOnly(String(data.get("confirm") ?? ""));

    els.changePinError.hidden = true;
    try {
      await invoke("change_pin", { currentPin, newPin, confirm });
      setPinModalOpen(false);
      toast("PIN updated");
    } catch (error) {
      els.changePinError.hidden = false;
      els.changePinError.textContent = String(error);
    }
  });

  els.changePinForm.querySelectorAll("input").forEach((input) => {
    input.addEventListener("input", () => {
      input.value = digitsOnly(input.value);
    });
  });
}

async function boot() {
  wireTitlebar();
  wireLock();
  wireApp();
  try {
    await refreshAuth();
  } catch (error) {
    showScreen("lock");
    setLockError(String(error));
  }
}

void boot();
