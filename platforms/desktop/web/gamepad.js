// islet gamepads for the browser build: reads the Gamepad API and reports
// the pads in the "standard" layout as bits (button N = bit N, left stick
// directions = bits 20..23). Called from platforms/desktop/src/gamepad.rs.
"use strict";
miniquad_add_plugin({
    name: "islet_gamepad",
    version: 1,
    register_plugin: function (importObject) {
        importObject.env.islet_gamepad_read = function () {
            var pads = navigator.getGamepads ? navigator.getGamepads() : [];
            var bits = 0;
            var any = false;
            for (var p = 0; p < pads.length; p++) {
                var pad = pads[p];
                if (!pad || !pad.connected) {
                    continue;
                }
                any = true;
                for (var i = 0; i < pad.buttons.length && i < 17; i++) {
                    if (pad.buttons[i].pressed) {
                        bits |= 1 << i;
                    }
                }
                if (pad.axes.length >= 2) {
                    var x = pad.axes[0], y = pad.axes[1];
                    if (y <= -0.5) { bits |= 1 << 20; }
                    if (y >= 0.5) { bits |= 1 << 21; }
                    if (x <= -0.5) { bits |= 1 << 22; }
                    if (x >= 0.5) { bits |= 1 << 23; }
                }
            }
            return any ? bits : -1;
        };
    },
});
