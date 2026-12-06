if (typeof globalThis.structuredClone === "undefined") {
  globalThis.structuredClone = function (value) {
    return value === undefined ? undefined : JSON.parse(JSON.stringify(value));
  };
}

// The solver asks for its parsers by module name, which lib.js keeps under `lib.lib`.
if (typeof globalThis.require === "undefined") {
  globalThis.require = function (name) {
    return lib.lib[name];
  };
}
