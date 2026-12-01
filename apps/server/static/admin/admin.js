"use strict";

const API = "/api/v1";
const TOKEN_KEY = "coroom.admin.token";
const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

let token = sessionStorage.getItem(TOKEN_KEY);
let me = null;
let roomsTimer = null;

class ApiError extends Error {
  constructor(status, code, message) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

async function api(method, path, body) {
  const headers = { Accept: "application/json" };
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (token) headers.Authorization = `Bearer ${token}`;
  let response;
  try {
    response = await fetch(API + path, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: "no-store",
    });
  } catch (err) {
    throw new ApiError(0, "network", "Could not reach the server. Is it still running?");
  }
  const text = await response.text();
  let data = null;
  try { data = text ? JSON.parse(text) : null; } catch { data = null; }
  if (!response.ok) {
    const message = data && data.message ? data.message : `The server answered ${response.status}.`;
    if (response.status === 401 && token) {
      setToken(null);
      show("login");
    }
    throw new ApiError(response.status, data && data.error, message);
  }
  return data;
}

function setToken(value) {
  token = value;
  if (value) sessionStorage.setItem(TOKEN_KEY, value);
  else sessionStorage.removeItem(TOKEN_KEY);
}

function notify(message, bad = false) {
  const status = $("#status");
  status.textContent = message;
  status.classList.toggle("bad", bad);
  status.hidden = false;
  clearTimeout(notify.timer);
  notify.timer = setTimeout(() => { status.hidden = true; }, bad ? 6000 : 3500);
}

function formError(form, message) {
  const error = $(".error", form);
  error.textContent = message || "";
  error.hidden = !message;
}

function el(tag, attrs = {}, ...children) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (key === "class") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else if (value !== false && value !== null && value !== undefined) node.setAttribute(key, value === true ? "" : value);
  }
  for (const child of children) {
    if (child === null || child === undefined) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

const dateFormat = new Intl.DateTimeFormat("en", { dateStyle: "medium", timeStyle: "short" });
function when(seconds) {
  return seconds ? dateFormat.format(new Date(seconds * 1000)) : "—";
}

function bytes(value) {
  if (value === null || value === undefined) return "—";
  const units = ["B", "kB", "MB", "GB", "TB"];
  let n = value;
  let unit = 0;
  while (n >= 1000 && unit < units.length - 1) { n /= 1000; unit += 1; }
  return `${n.toLocaleString("en", { maximumFractionDigits: unit === 0 ? 0 : 1 })} ${units[unit]}`;
}

function show(view) {
  for (const name of ["setup", "login", "app"]) $(`#view-${name}`).hidden = name !== view;
  $("#session").hidden = view !== "app";
  if (view !== "app" && roomsTimer) { clearInterval(roomsTimer); roomsTimer = null; }
  const first = $(`#view-${view} input`);
  if (first) first.focus();
}

function busy(form, on) {
  for (const button of $$("button", form)) button.disabled = on;
}

async function boot() {
  try {
    const setup = await api("GET", "/setup");
    $("#server-host").textContent = setup.server_host;
    $("#server-version").textContent = `v${setup.version}`;
    document.title = `coroom · ${setup.server_host}`;
    if (setup.needed) return show("setup");
  } catch (err) {
    notify(err.message, true);
  }
  if (!token) return show("login");
  try {
    me = await api("GET", "/me");
    enterApp();
  } catch {
    show("login");
  }
}

$("#setup-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const data = Object.fromEntries(new FormData(form));
  if (!form.checkValidity()) return formError(form, "Check the fields: a username of 3 to 32 characters and a password of at least 12.");
  if (data.password !== data.password2) return formError(form, "The passwords do not match.");
  formError(form, "");
  busy(form, true);
  try {
    await api("POST", "/setup", { username: data.username, password: data.password, display_name: data.display_name || undefined });
    const session = await api("POST", "/auth/login", { username: data.username, password: data.password });
    setToken(session.token);
    me = { user: session.user };
    notify("Administrator created. You can now add your friends.");
    enterApp();
  } catch (err) {
    formError(form, err.message);
  } finally {
    busy(form, false);
  }
});

$("#login-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  const form = event.currentTarget;
  const data = Object.fromEntries(new FormData(form));
  if (!data.username || !data.password) return formError(form, "Enter your username and your password.");
  formError(form, "");
  busy(form, true);
  try {
    const session = await api("POST", "/auth/login", { username: data.username, password: data.password });
    setToken(session.token);
    me = { user: session.user };
    form.reset();
    enterApp();
  } catch (err) {
    formError(form, err.message);
  } finally {
    busy(form, false);
  }
});

$("#logout").addEventListener("click", async () => {
  try { await api("POST", "/auth/logout"); } catch {}
  setToken(null);
  me = null;
  show("login");
});

function enterApp() {
  $("#session-user").textContent = me.user.display_name || me.user.username;
  show("app");
  select(location.hash.slice(1) || "users");
}

document.addEventListener("DOMContentLoaded", boot);
