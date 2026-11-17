// islet storage for the browser build: keeps the save blob (slot 0) and the
// settings (slot 1) in localStorage (as hex). Loaded after mq_js_bundle.js, which provides
// `miniquad_add_plugin` and `wasm_memory`. Called from
// platforms/desktop/src/storage.rs.
"use strict";
miniquad_add_plugin({
    name: "islet_storage",
    version: 1,
    register_plugin: function (importObject) {
        var keys = ["islet_save", "islet_settings"];
        importObject.env.islet_storage_write = function (slot, ptr, len) {
            var bytes = new Uint8Array(wasm_memory.buffer, ptr, len);
            var hex = "";
            for (var i = 0; i < bytes.length; i++) {
                hex += (bytes[i] < 16 ? "0" : "") + bytes[i].toString(16);
            }
            try {
                localStorage.setItem(keys[slot], hex);
            } catch (e) {
                console.warn("islet: could not save", e);
            }
        };
        importObject.env.islet_storage_read = function (slot, ptr, max) {
            var hex = null;
            try {
                hex = localStorage.getItem(keys[slot]);
            } catch (e) {}
            if (!hex) {
                return -1;
            }
            var n = Math.min(max, hex.length >> 1);
            var out = new Uint8Array(wasm_memory.buffer, ptr, n);
            for (var i = 0; i < n; i++) {
                out[i] = parseInt(hex.substr(i * 2, 2), 16);
            }
            return n;
        };
    },
});
