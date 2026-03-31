// ledjs standard library (prelude)
// Auto-included when using `ledjs push --lib` or `ledjs run --lib`
// All functions use integer math only (mquickjs has no floats)

// ============================================================
// Power & Brightness
// ============================================================

// Global brightness (0-255), applied by led() wrapper
var _brightness = 255;

// Max total RGB per LED (power limit, default 255)
var _maxPower = 255;

// Set global brightness (0-255)
function setBrightness(b) {
    if (b < 0) { b = 0; }
    if (b > 255) { b = 255; }
    _brightness = b;
}

// Set max RGB total per LED (power management)
// e.g. setMaxPower(255) means r+g+b <= 255
function setMaxPower(max) {
    if (max < 0) { max = 0; }
    if (max > 765) { max = 765; }
    _maxPower = max;
}

// Set LED with brightness and power limit applied
function led(i, r, g, b) {
    // Apply brightness
    r = (r * _brightness) / 255;
    g = (g * _brightness) / 255;
    b = (b * _brightness) / 255;

    // Apply power limit
    var total = r + g + b;
    if (total > _maxPower) {
        var scale = (_maxPower * 100) / total;
        r = (r * scale) / 100;
        g = (g * scale) / 100;
        b = (b * scale) / 100;
    }

    // Clamp
    if (r < 0) { r = 0; } if (r > 255) { r = 255; }
    if (g < 0) { g = 0; } if (g > 255) { g = 255; }
    if (b < 0) { b = 0; } if (b > 255) { b = 255; }

    setLed(i, r, g, b);
}

// Fill all LEDs with one color (brightness/power applied)
function fill(r, g, b) {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        led(i, r, g, b);
        i = i + 1;
    }
}

// Turn all LEDs off
function clear() {
    setAll(0, 0, 0);
}

// ============================================================
// Color Utilities (integer math)
// ============================================================

// HSV to RGB (h: 0-359, s: 0-255, v: 0-255)
// Returns array [r, g, b]
function hsvToRgb(h, s, v) {
    if (s == 0) { return [v, v, v]; }

    h = h % 360;
    if (h < 0) { h = h + 360; }

    var region = h / 60;
    var remainder = (h - (region * 60)) * 255 / 60;

    var p = (v * (255 - s)) / 255;
    var q = (v * (255 - (s * remainder) / 255)) / 255;
    var t = (v * (255 - (s * (255 - remainder)) / 255)) / 255;

    if (region == 0) { return [v, t, p]; }
    if (region == 1) { return [q, v, p]; }
    if (region == 2) { return [p, v, t]; }
    if (region == 3) { return [p, q, v]; }
    if (region == 4) { return [t, p, v]; }
    return [v, p, q];
}

// Write HSV color directly to one LED without allocating an RGB array
function ledHsv(i, h, s, v) {
    if (s == 0) {
        led(i, v, v, v);
        return;
    }

    h = h % 360;
    if (h < 0) { h = h + 360; }

    var region = h / 60;
    var remainder = (h - (region * 60)) * 255 / 60;

    var p = (v * (255 - s)) / 255;
    var q = (v * (255 - (s * remainder) / 255)) / 255;
    var t = (v * (255 - (s * (255 - remainder)) / 255)) / 255;

    if (region == 0) { led(i, v, t, p); return; }
    if (region == 1) { led(i, q, v, p); return; }
    if (region == 2) { led(i, p, v, t); return; }
    if (region == 3) { led(i, p, q, v); return; }
    if (region == 4) { led(i, t, p, v); return; }
    led(i, v, p, q);
}

// Color wheel (0-767) — smooth RGB transition
// Returns array [r, g, b]
function wheel(pos) {
    pos = pos % 768;
    if (pos < 0) { pos = pos + 768; }

    if (pos < 256) {
        return [255 - pos, pos, 0];
    }
    if (pos < 512) {
        pos = pos - 256;
        return [0, 255 - pos, pos];
    }
    pos = pos - 512;
    return [pos, 0, 255 - pos];
}

function wheelRgbR(pos) {
    pos = pos % 768;
    if (pos < 0) { pos = pos + 768; }
    if (pos < 256) { return 255 - pos; }
    if (pos < 512) { return 0; }
    pos = pos - 512;
    return pos;
}

function wheelRgbG(pos) {
    pos = pos % 768;
    if (pos < 0) { pos = pos + 768; }
    if (pos < 256) { return pos; }
    if (pos < 512) {
        pos = pos - 256;
        return 255 - pos;
    }
    return 0;
}

function wheelRgbB(pos) {
    pos = pos % 768;
    if (pos < 0) { pos = pos + 768; }
    if (pos < 256) { return 0; }
    if (pos < 512) {
        pos = pos - 256;
        return pos;
    }
    pos = pos - 512;
    return 255 - pos;
}

// Linear interpolation between two values (t: 0-255)
function lerp(a, b, t) {
    return a + ((b - a) * t) / 255;
}

// Lerp between two RGB colors (t: 0-255)
// Returns array [r, g, b]
function lerpColor(c1, c2, t) {
    return [
        lerp(c1[0], c2[0], t),
        lerp(c1[1], c2[1], t),
        lerp(c1[2], c2[2], t)
    ];
}

// ============================================================
// Timing Utilities (frame-based, ~60fps)
// ============================================================

// Global frame counter (auto-incremented by tick())
var _frame = 0;

// Call this at the start of update() to auto-increment frame counter
function tick() {
    _frame = _frame + 1;
    return _frame;
}

// Check if current frame is at interval (e.g. every 10 frames)
function every(interval) {
    return (_frame % interval) == 0;
}

// Convert milliseconds to frames (~60fps)
function msToFrames(ms) {
    return (ms * 60) / 1000;
}

// Check if N frames have passed since a given start frame
function elapsed(startFrame, durationFrames) {
    return (_frame - startFrame) >= durationFrames;
}

// Get progress (0-255) through a duration starting from startFrame
function progress(startFrame, durationFrames) {
    var p = ((_frame - startFrame) * 255) / durationFrames;
    if (p < 0) { p = 0; }
    if (p > 255) { p = 255; }
    return p;
}

function _atLeastOne(v) {
    if (v < 1) { return 1; }
    return v;
}

// ============================================================
// Basic Effect Patterns
// ============================================================

// Solid color on all LEDs
// 中文：整条灯带显示纯色常亮
function effectSolid(r, g, b) {
    fill(r, g, b);
}

// Chase effect — single dot moving along the strip
// speed: frames between steps
// 中文：单个光点沿灯带追逐移动
function effectChase(r, g, b, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var pos = (_frame / speed) % count;
    clear();
    led(pos, r, g, b);
}

// Rainbow cycle across all LEDs
// speed: color shift per frame
// 中文：整条灯带按彩虹色循环滚动
function effectRainbow(speed) {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var pos = _frame * speed + i * (768 / count);
        led(i, wheelRgbR(pos), wheelRgbG(pos), wheelRgbB(pos));
        i = i + 1;
    }
}

// Breathe/pulse effect — fade in and out
// period: total frames for one full cycle
// Returns brightness 0-255
function breathe(period) {
    period = _atLeastOne(period);
    var half = period / 2;
    if (half < 1) { half = 1; }
    var pos = _frame % period;
    if (pos < half) {
        return (pos * 255) / half;
    }
    return ((period - pos) * 255) / half;
}

// Blink effect — on/off at interval
// onFrames: frames on, offFrames: frames off
// Returns 1 or 0
function blink(onFrames, offFrames) {
    onFrames = clamp(onFrames, 0, 2147483647);
    offFrames = clamp(offFrames, 0, 2147483647);
    var cycle = onFrames + offFrames;
    cycle = _atLeastOne(cycle);
    var pos = _frame % cycle;
    if (pos < onFrames) { return 1; }
    return 0;
}

// Alternating pattern — split LEDs into groups
// groupSize: how many LEDs per group
// Returns 0 or 1 for group index at position i
function alternate(i, groupSize) {
    groupSize = _atLeastOne(groupSize);
    return ((i / groupSize) % 2);
}

// ============================================================
// Pseudo-random number generator (xorshift32)
// ============================================================

var _rngState = 2463534242;

function seedRandom(s) {
    _rngState = (s ^ 1831565813) >>> 0;
    if (_rngState == 0) { _rngState = 1; }
}

function _nextRandom32() {
    var x = _rngState >>> 0;
    x = (x ^ (x << 13)) >>> 0;
    x = (x ^ (x >>> 17)) >>> 0;
    x = (x ^ (x << 5)) >>> 0;
    _rngState = x >>> 0;
    return _rngState;
}

// Returns pseudo-random number 0 to max-1
function random(max) {
    if (max < 1) { return 0; }
    return _nextRandom32() % max;
}

// ============================================================
// Math Helpers
// ============================================================

// Absolute value
function abs(x) {
    if (x < 0) { return 0 - x; }
    return x;
}

// Clamp value to range
function clamp(v, lo, hi) {
    if (v < lo) { return lo; }
    if (v > hi) { return hi; }
    return v;
}

// Map value from [inLo,inHi] to [outLo,outHi]
function map(v, inLo, inHi, outLo, outHi) {
    return outLo + ((v - inLo) * (outHi - outLo)) / (inHi - inLo);
}

// Integer sine approximation (0-255 input, returns -255..255)
// Uses parabolic approximation
function sin255(x) {
    x = x % 256;
    if (x < 0) { x = x + 256; }
    var sign = 1;
    var q = x;
    if (q >= 128) {
        sign = -1;
        q = q - 128;
    }
    if (q > 64) {
        q = 128 - q;
    }
    var tri = (q * 255) / 64;
    var smooth = (tri * (510 - tri)) / 255;
    return sign * smooth;
}

// Smooth wave 0-255 (period in frames)
function wave(period) {
    period = _atLeastOne(period);
    var pos = (_frame * 256 / period) % 256;
    var s = sin255(pos);
    return (s + 255) / 2;
}

// Triangle wave 0-255 (period in frames)
function triangle(period) {
    period = _atLeastOne(period);
    var pos = _frame % period;
    var half = period / 2;
    if (half < 1) { half = 1; }
    if (pos < half) {
        return (pos * 255) / half;
    }
    return ((period - pos) * 255) / half;
}

// Sawtooth wave 0-255 (period in frames)
function sawtooth(period) {
    period = _atLeastOne(period);
    return (_frame % period) * 255 / period;
}

// ============================================================
// Color Palette Helpers
// ============================================================

// Blend two colors: ratio 0=c1, 255=c2
function blend(c1, c2, ratio) {
    return [
        lerp(c1[0], c2[0], ratio),
        lerp(c1[1], c2[1], ratio),
        lerp(c1[2], c2[2], ratio)
    ];
}

// Dim a color by factor (0-255)
function dim(c, factor) {
    return [(c[0] * factor) / 255, (c[1] * factor) / 255, (c[2] * factor) / 255];
}

// ============================================================
// Advanced Effect Patterns
// ============================================================

// --- Meteor / Shooting Star ---
// A bright head with fading tail, moves along strip
// tailLen: length of fading tail, speed: frames per step, dir: 1=forward -1=reverse
// 中文：流星效果，明亮头部带单侧拖尾
function effectMeteor(r, g, b, tailLen, speed, dir) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    if (tailLen < 0) { tailLen = 0; }
    var totalLen = count + tailLen;
    var pos = (_frame / speed) % totalLen;
    if (dir < 0) { pos = totalLen - 1 - pos; }
    var i = 0;
    while (i < count) {
        var dist = pos - i;
        if (dir < 0) { dist = i - pos; }
        if (dist == 0) {
            led(i, r, g, b);
        } else if (dist > 0 && dist <= tailLen) {
            var fade = 255 - (dist * 255 / tailLen);
            if (fade < 0) { fade = 0; }
            led(i, (r * fade) / 255, (g * fade) / 255, (b * fade) / 255);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Meteor with random sparkle decay ---
// 中文：流星雨效果，拖尾带轻微随机闪烁
function effectMeteorRain(r, g, b, tailLen, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    if (tailLen < 1) { tailLen = 1; }
    var totalLen = count + tailLen;
    var pos = (_frame / speed) % totalLen;
    var i = 0;
    while (i < count) {
        var dist = pos - i;
        if (dist == 0) {
            led(i, r, g, b);
        } else if (dist > 0 && dist <= tailLen) {
            var fade = 255 - (dist * 190 / (tailLen + 1));
            var shimmer = 180 + ((sin255((_frame * 18 + i * 31) % 256) + 255) * 60) / 255;
            var bright = (fade * shimmer) / 255;
            if (bright < 0) { bright = 0; }
            if (bright > 255) { bright = 255; }
            led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        } else if (dist == -1 && pos > 0) {
            led(i, r / 6, g / 6, b / 6);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Fire / Flame simulation ---
// Heat-based fire effect, intensity 1-10
var _fireHeat = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];

// 中文：火焰模拟，自底向上扩散的热量效果
function effectFire(intensity) {
    intensity = clamp(intensity, 0, 10);
    var count = getLedCount();
    var i = 0;
    // Step 1: cool down
    while (i < count) {
        var cooling = random(20) + 10;
        if (_fireHeat[i] === undefined) { _fireHeat[i] = 0; }
        _fireHeat[i] = _fireHeat[i] - cooling;
        if (_fireHeat[i] < 0) { _fireHeat[i] = 0; }
        i = i + 1;
    }
    // Step 2: heat diffuse upward
    i = count - 1;
    while (i >= 2) {
        _fireHeat[i] = (_fireHeat[i - 1] + _fireHeat[i - 2] + _fireHeat[i - 2]) / 3;
        i = i - 1;
    }
    // Step 3: ignite at bottom
    if (random(10) < intensity) {
        var spark = random(3);
        _fireHeat[spark] = _fireHeat[spark] + random(100) + 160;
        if (_fireHeat[spark] > 600) { _fireHeat[spark] = 600; }
    }
    // Step 4: map heat to color
    i = 0;
    while (i < count) {
        var h = _fireHeat[i];
        if (h === undefined) { h = 0; }
        var rr = 0; var gg = 0; var bb = 0;
        if (h > 0) {
            rr = h / 2;
            if (rr > 255) { rr = 255; }
            gg = (h - 200) / 2;
            if (gg < 0) { gg = 0; }
            if (gg > 255) { gg = 255; }
            bb = (h - 450);
            if (bb < 0) { bb = 0; }
            if (bb > 255) { bb = 255; }
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Ice/Blue Fire ---
// 中文：冰焰效果，结构和火焰相同但偏冷蓝色
function effectIceFire(intensity) {
    intensity = clamp(intensity, 0, 10);
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var cooling = random(20) + 10;
        if (_fireHeat[i] === undefined) { _fireHeat[i] = 0; }
        _fireHeat[i] = _fireHeat[i] - cooling;
        if (_fireHeat[i] < 0) { _fireHeat[i] = 0; }
        i = i + 1;
    }
    i = count - 1;
    while (i >= 2) {
        _fireHeat[i] = (_fireHeat[i - 1] + _fireHeat[i - 2] + _fireHeat[i - 2]) / 3;
        i = i - 1;
    }
    if (random(10) < intensity) {
        var spark = random(3);
        _fireHeat[spark] = _fireHeat[spark] + random(100) + 160;
        if (_fireHeat[spark] > 600) { _fireHeat[spark] = 600; }
    }
    i = 0;
    while (i < count) {
        var h = _fireHeat[i];
        if (h === undefined) { h = 0; }
        var rr = 0; var gg = 0; var bb = 0;
        if (h > 0) {
            bb = h / 2;
            if (bb > 255) { bb = 255; }
            gg = (h - 200) / 2;
            if (gg < 0) { gg = 0; }
            if (gg > 255) { gg = 255; }
            rr = (h - 450);
            if (rr < 0) { rr = 0; }
            if (rr > 255) { rr = 255; }
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Lightning / Flash ---
// Random bright white flash with afterglow
var _lightningTimer = 0;
var _lightningPos = 0;
var _lightningRecharge = 0;
var _lightningBursts = 0;
var _lightningWidth = 1;

// 中文：闪电效果，随机白光爆闪并带微弱余辉
function effectLightning(frequency) {
    var count = getLedCount();
    frequency = clamp(frequency, 1, 30);
    if (_lightningRecharge > 0) { _lightningRecharge = _lightningRecharge - 1; }
    if (_lightningTimer <= 0) {
        if (_lightningBursts > 0) {
            _lightningTimer = 1 + random(2);
            _lightningBursts = _lightningBursts - 1;
            _lightningPos = clamp(_lightningPos + random(5) - 2, 0, count - 1);
            _lightningWidth = 1 + random(3);
        } else if (_lightningRecharge == 0 && random(100) < frequency) {
            _lightningTimer = 2 + random(2);
            _lightningBursts = 1 + random(2);
            _lightningPos = random(count);
            _lightningWidth = 1 + random(2);
            _lightningRecharge = 8 + random(16);
        }
    }

    var ambient = 2 + ((sin255((_frame * 3) % 256) + 255) * 2) / 255;
    var i = 0;
    while (i < count) {
        led(i, ambient / 2, ambient / 2, ambient);
        i = i + 1;
    }

    if (_lightningTimer > 0) {
        var bright = 150 + _lightningTimer * 45;
        i = _lightningPos - (_lightningWidth + 1);
        if (i < 0) { i = 0; }
        while (i <= _lightningPos + _lightningWidth + 1 && i < count) {
            var dist = abs(i - _lightningPos);
            var falloff = 255 - (dist * 180 / (_lightningWidth + 1));
            if (falloff < 0) { falloff = 0; }
            var v = (bright * falloff) / 255;
            if (v > 255) { v = 255; }
            led(i, v, v, clamp((v * 220) / 255, 0, 255));
            i = i + 1;
        }
        _lightningTimer = _lightningTimer - 1;
    }
}

// --- Pulse (expanding from center) ---
// Radiates outward from center, with color
// 中文：脉冲扩散，从中心向两侧推出一圈亮带
function effectPulse(r, g, b, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var center = (count - 1) / 2;
    var maxDist = center + 1;
    var phase = (_frame * 255 / speed) % (maxDist * 255);
    var waveFront = phase / 255;
    var i = 0;
    while (i < count) {
        var dist = abs(i - center);
        var diff = abs(dist * 4 - waveFront * 4);
        var bright = 255 - diff * 60;
        if (bright < 0) { bright = 0; }
        led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        i = i + 1;
    }
}

// --- Multi-dot chase ---
// numDots dots evenly spaced, chasing along the strip
// 中文：多光点追逐，多个光点等间距绕灯带前进
function effectMultiChase(r, g, b, numDots, speed) {
    var count = getLedCount();
    numDots = _atLeastOne(numDots);
    speed = _atLeastOne(speed);
    var spacing = count / numDots;
    if (spacing < 1) { spacing = 1; }
    var offset = (_frame / speed) % count;
    clear();
    var d = 0;
    while (d < numDots) {
        var pos = (offset + d * spacing) % count;
        led(pos, r, g, b);
        d = d + 1;
    }
}

// --- Multi-chase with tails ---
// 中文：多光点拖尾追逐，比纯追逐更有速度感
function effectMultiChaseTail(r, g, b, numDots, tailLen, speed) {
    var count = getLedCount();
    numDots = _atLeastOne(numDots);
    speed = _atLeastOne(speed);
    var spacing = count / numDots;
    if (spacing < 1) { spacing = 1; }
    var offset = (_frame / speed) % count;
    clear();
    var d = 0;
    while (d < numDots) {
        var headPos = (offset + d * spacing) % count;
        var t = 0;
        while (t <= tailLen) {
            var p = headPos - t;
            if (p < 0) { p = p + count; }
            var fade = 255 - (t * 255 / (tailLen + 1));
            if (fade < 0) { fade = 0; }
            led(p, (r * fade) / 255, (g * fade) / 255, (b * fade) / 255);
            t = t + 1;
        }
        d = d + 1;
    }
}

// --- Wave effect ---
// Smooth sine-like wave traveling along strip
// 中文：波浪效果，亮度像波峰一样沿灯带推进
function effectWave(r, g, b, speed, waveLen) {
    var count = getLedCount();
    waveLen = _atLeastOne(waveLen);
    var i = 0;
    while (i < count) {
        var phase = (_frame * speed + i * 256 / waveLen) % 256;
        var s = sin255(phase);
        var bright = (s + 255) / 2;
        led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        i = i + 1;
    }
}

// --- Dual wave (two colors interleaved) ---
// 中文：双色波浪，两种颜色之间平滑往返过渡
function effectDualWave(r1, g1, b1, r2, g2, b2, speed) {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var phase = (_frame * speed + i * 32) % 256;
        var s = sin255(phase);
        var t = (s + 255) / 2;
        var rr = lerp(r1, r2, t);
        var gg = lerp(g1, g2, t);
        var bb = lerp(b1, b2, t);
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// Internal state for sparkle/twinkle effects
var _sparkleR = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _sparkleG = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _sparkleB = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _twinklePhase = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _twinkleSpeed = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _twinkleActive = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];

// --- Sparkle (random twinkle) ---
// 中文：单色星闪，随机点亮并带短暂残影
function effectSparkle(r, g, b, density) {
    var count = getLedCount();
    density = clamp(density, 0, 100);
    var i = 0;
    while (i < count) {
        if (_sparkleR[i] === undefined) { _sparkleR[i] = 0; }
        if (_sparkleG[i] === undefined) { _sparkleG[i] = 0; }
        if (_sparkleB[i] === undefined) { _sparkleB[i] = 0; }
        _sparkleR[i] = (_sparkleR[i] * 180) / 255;
        _sparkleG[i] = (_sparkleG[i] * 180) / 255;
        _sparkleB[i] = (_sparkleB[i] * 180) / 255;
        if (random(100) < density) {
            _sparkleR[i] = r;
            _sparkleG[i] = g;
            _sparkleB[i] = b;
        }
        led(i, _sparkleR[i], _sparkleG[i], _sparkleB[i]);
        i = i + 1;
    }
}

// --- Color sparkle (random colors) ---
// 中文：彩色星闪，每次闪烁都会随机抽取颜色
function effectColorSparkle(density) {
    var count = getLedCount();
    density = clamp(density, 0, 100);
    var i = 0;
    while (i < count) {
        if (_sparkleR[i] === undefined) { _sparkleR[i] = 0; }
        if (_sparkleG[i] === undefined) { _sparkleG[i] = 0; }
        if (_sparkleB[i] === undefined) { _sparkleB[i] = 0; }
        _sparkleR[i] = (_sparkleR[i] * 180) / 255;
        _sparkleG[i] = (_sparkleG[i] * 180) / 255;
        _sparkleB[i] = (_sparkleB[i] * 180) / 255;
        if (random(100) < density) {
            var colorPos = random(768);
            _sparkleR[i] = wheelRgbR(colorPos);
            _sparkleG[i] = wheelRgbG(colorPos);
            _sparkleB[i] = wheelRgbB(colorPos);
        }
        led(i, _sparkleR[i], _sparkleG[i], _sparkleB[i]);
        i = i + 1;
    }
}

// 中文：柔和星烁，每颗灯独立淡入淡出
function effectTwinkle(r, g, b) {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        if (_twinklePhase[i] === undefined) { _twinklePhase[i] = 0; }
        if (_twinkleSpeed[i] === undefined) { _twinkleSpeed[i] = 0; }
        if (_twinkleActive[i] === undefined) { _twinkleActive[i] = 0; }
        if (_twinkleActive[i] == 0) {
            if (random(1000) < 18) {
                _twinkleActive[i] = 1;
                _twinklePhase[i] = 0;
                _twinkleSpeed[i] = 4 + random(8);
            }
            led(i, 0, 0, 0);
            i = i + 1;
            continue;
        }
        _twinklePhase[i] = _twinklePhase[i] + _twinkleSpeed[i];
        var p = _twinklePhase[i];
        var bright = 0;
        if (p < 256) { bright = p; } else { bright = 511 - p; }
        if (bright < 0) { bright = 0; }
        if (p >= 511) {
            _twinklePhase[i] = 0;
            _twinkleActive[i] = 0;
            bright = 0;
        }
        led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        i = i + 1;
    }
}

// --- Comet (bright head, smooth gradient tail) ---
// 中文：彗星效果，头亮尾柔和，适合做滑顺扫光
function effectComet(r, g, b, tailLen, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    if (tailLen < 0) { tailLen = 0; }
    var pos = (_frame / speed) % (count + tailLen);
    var i = 0;
    while (i < count) {
        var dist = pos - i;
        if (dist >= 0 && dist <= tailLen) {
            var bright = 255 - (dist * 255 / (tailLen + 1));
            // Quadratic falloff for smoother tail
            bright = (bright * bright) / 255;
            led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Bounce (dot bouncing back and forth) ---
// 中文：来回弹跳的单光点
function effectBounce(r, g, b, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var period = (count - 1) * 2;
    if (period < 2) { period = 2; }
    var raw = (_frame / speed) % period;
    var pos = 0;
    if (raw < count) { pos = raw; } else { pos = period - raw; }
    clear();
    led(pos, r, g, b);
}

// --- Bounce with tail ---
// 中文：带拖尾的来回弹跳光点
function effectBounceTail(r, g, b, tailLen, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var period = (count - 1) * 2;
    if (period < 2) { period = 2; }
    var raw = (_frame / speed) % period;
    var pos = 0;
    if (raw < count) { pos = raw; } else { pos = period - raw; }
    clear();
    var i = 0;
    while (i < count) {
        var dist = abs(i - pos);
        if (dist <= tailLen) {
            var bright = 255 - (dist * 255 / (tailLen + 1));
            led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        }
        i = i + 1;
    }
}

// --- Theater chase (alternating groups shift) ---
// 中文：剧院追逐灯，按组交替亮灭并整体平移
function effectTheaterChase(r, g, b, groupSize) {
    var count = getLedCount();
    groupSize = _atLeastOne(groupSize);
    var shift = (_frame / 4) % groupSize;
    var i = 0;
    while (i < count) {
        if ((i + shift) % (groupSize * 2) < groupSize) {
            led(i, r, g, b);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Gradient (static or scrolling gradient between two colors) ---
// 中文：双端渐变，可静态显示也可沿灯带滚动
function effectGradient(r1, g1, b1, r2, g2, b2, scroll) {
    var count = getLedCount();
    if (count < 1) { return; }
    if (count == 1) {
        led(0, r1, g1, b1);
        return;
    }
    var i = 0;
    while (i < count) {
        var t = ((i * 255) / (count - 1) + _frame * scroll) % 256;
        if (t < 0) { t = t + 256; }
        led(i, lerp(r1, r2, t), lerp(g1, g2, t), lerp(b1, b2, t));
        i = i + 1;
    }
}

// --- Stack (LEDs fill up one by one then drain) ---
// 中文：堆叠效果，从一端逐颗填满再逐颗退回
function effectStack(r, g, b, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var cycle = count * 2;
    var pos = (_frame / speed) % cycle;
    var fillLevel = 0;
    if (pos < count) { fillLevel = pos; } else { fillLevel = cycle - pos; }
    var i = 0;
    while (i < count) {
        if (i <= fillLevel) {
            led(i, r, g, b);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Scanner (Larson scanner / KITT) ---
// 中文：扫描器效果，像 KITT 那样左右来回扫动
function effectScanner(r, g, b, width, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    if (width < 0) { width = 0; }
    var period = (count - 1) * 2;
    if (period < 2) { period = 2; }
    var raw = (_frame / speed) % period;
    var center = 0;
    if (raw < count) { center = raw; } else { center = period - raw; }
    var i = 0;
    while (i < count) {
        var dist = abs(i - center);
        if (dist <= width) {
            var bright = 255 - (dist * 255 / (width + 1));
            bright = (bright * bright) / 255;
            led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        } else {
            led(i, 0, 0, 0);
        }
        i = i + 1;
    }
}

// --- Ripple (traveling rings from center) ---
function effectRipple(r, g, b, speed, spacing) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    spacing = _atLeastOne(spacing);
    var center = (count - 1) / 2;
    var i = 0;
    while (i < count) {
        var dist = abs(i - center);
        var phase = (_frame * speed * 8 - dist * spacing * 32) % 256;
        if (phase < 0) { phase = phase + 256; }
        var waveBright = sin255(phase);
        if (waveBright < 0) { waveBright = 0; }
        var base = 25 + ((sin255((_frame * 3 + i * 18) % 256) + 255) * 30) / 255;
        var bright = base + (waveBright * 200) / 255;
        if (bright > 255) { bright = 255; }
        led(i, (r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
        i = i + 1;
    }
}

// --- Plasma (flowing multi-color field) ---
function effectPlasma(speed, scale) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    scale = _atLeastOne(scale);
    var i = 0;
    while (i < count) {
        var flow = (sin255((_frame * speed * 5 + i * 24) % 256) + 255) / 2;
        var swirl = (sin255((_frame * speed * 3 + (i * 256) / scale + 96) % 256) + 255) / 2;
        var colorPos = (_frame * speed * 14 + i * (768 / count) + flow + swirl) % 768;
        var bright = 70 + (swirl * 140) / 255;
        if (bright > 255) { bright = 255; }
        led(
            i,
            (wheelRgbR(colorPos) * bright) / 255,
            (wheelRgbG(colorPos) * bright) / 255,
            (wheelRgbB(colorPos) * bright) / 255
        );
        i = i + 1;
    }
}

// ============================================================
// Style Effects (themed presets)
// ============================================================

// --- Cyberpunk (neon pink/cyan glitch) ---
// 中文：赛博朋克风，霓虹粉青交替并偶发故障闪白
var _cyberpunkGlitchTimer = 0;
var _cyberpunkGlitchPos = 0;
var _cyberpunkGlitchWidth = 0;

function styleCyberpunk() {
    var count = getLedCount();
    if (_cyberpunkGlitchTimer > 0) {
        _cyberpunkGlitchTimer = _cyberpunkGlitchTimer - 1;
    } else if (random(100) < 6) {
        _cyberpunkGlitchTimer = 1 + random(2);
        _cyberpunkGlitchPos = random(count);
        _cyberpunkGlitchWidth = 1 + random(3);
    }
    var i = 0;
    while (i < count) {
        var base = 150 + ((sin255((_frame * 5 + i * 21) % 256) + 255) * 55) / 255;
        var phase = (_frame * 4 + i * 42) % 512;
        var rr = 0; var gg = 0; var bb = 0;
        if (phase < 256) {
            rr = 170 + (base * 85) / 255;
            gg = 20 + (base * 35) / 255;
            bb = 80 + (base * 120) / 255;
        } else {
            rr = 20 + (base * 40) / 255;
            gg = 150 + (base * 90) / 255;
            bb = 160 + (base * 95) / 255;
        }
        if (_cyberpunkGlitchTimer > 0) {
            var dist = abs(i - _cyberpunkGlitchPos);
            if (dist <= _cyberpunkGlitchWidth) {
                var glitch = 255 - (dist * 140 / (_cyberpunkGlitchWidth + 1));
                rr = clamp(rr + glitch / 4, 0, 255);
                gg = clamp(gg + glitch / 8, 0, 255);
                bb = clamp(bb + glitch / 3, 0, 255);
            } else if (((_frame + i) % 5) == 0) {
                rr = (rr * 180) / 255;
                gg = (gg * 140) / 255;
                bb = (bb * 200) / 255;
            }
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Vaporwave (pastel pink / purple / cyan) ---
// 中文：蒸汽波风格，粉紫青之间缓慢漂移
function styleVaporwave() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var phase = (_frame * 2 + i * 50) % 768;
        var rr = 0; var gg = 0; var bb = 0;
        if (phase < 256) {
            // Pink to purple
            rr = 255 - phase / 3;
            gg = 100 + phase / 6;
            bb = 180 + phase / 4;
        } else if (phase < 512) {
            // Purple to cyan
            var p = phase - 256;
            rr = 170 - (p * 150) / 256;
            gg = 140 + (p * 115) / 256;
            bb = 245;
        } else {
            // Cyan to pink
            var p2 = phase - 512;
            rr = 20 + (p2 * 235) / 256;
            gg = 255 - (p2 * 155) / 256;
            bb = 245 - (p2 * 65) / 256;
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Ocean (blue-green waves) ---
// 中文：海洋风格，蓝绿波纹彼此叠加
function styleOcean() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var w1 = sin255((_frame * 3 + i * 30) % 256);
        var w2 = sin255((_frame * 2 + i * 50 + 128) % 256);
        var combined = (w1 + w2 + 510) / 4;
        var rr = 0;
        var gg = (combined * 180) / 255;
        var bb = 80 + (combined * 175) / 255;
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Lava (red-orange-yellow pulsing) ---
// 中文：熔岩风格，偏红橙的热流起伏
function styleLava() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var w = sin255((_frame * 2 + i * 45) % 256);
        var heat = (w + 255) / 2;
        var rr = 180 + (heat * 75) / 255;
        if (rr > 255) { rr = 255; }
        var gg = (heat * 120) / 255;
        var bb = (heat * 20) / 255;
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Forest (green tones twinkling) ---
// 中文：森林风格，深浅绿色中夹杂萤火虫闪点
function styleForest() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var w = sin255((_frame * 2 + i * 60) % 256);
        var v = (w + 255) / 2;
        var rr = (v * 30) / 255;
        var gg = 60 + (v * 195) / 255;
        var bb = (v * 40) / 255;
        // Occasional firefly
        if (random(200) < 2) {
            rr = 200;
            gg = 255;
            bb = 100;
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Aurora (northern lights) ---
// 中文：极光风格，绿色到青紫色的流动幕布
function styleAurora() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var w1 = sin255((_frame * 1 + i * 35) % 256);
        var w2 = sin255((_frame * 2 + i * 20 + 100) % 256);
        var t = ((w1 + w2 + 510) * 255) / 510;
        // Green to purple via cyan
        ledHsv(i, 90 + t / 4, 200, 60 + t / 3);
        i = i + 1;
    }
}

// --- Sunset (warm gradient shifting) ---
// 中文：日落风格，暖色渐变里带一点粉紫余晖
function styleSunset() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var phase = (_frame + i * 20) % 360;
        // Red -> orange -> pink -> purple cycle
        var hue = (phase + 350) % 360;
        if (hue > 50) { hue = 50 - (hue - 50) / 3; }
        if (hue < 0) { hue = hue + 360; }
        ledHsv(i, hue, 220, 200 + sin255((_frame + i * 30) % 256) / 5);
        i = i + 1;
    }
}

// --- Galaxy (deep purple/blue with star sparkles) ---
// 中文：银河风格，深蓝紫底色上点缀零星星光
function styleGalaxy() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        // Base: deep blue-purple
        var w = sin255((_frame + i * 40) % 256);
        var base = (w + 255) / 2;
        var rr = 20 + (base * 40) / 255;
        var gg = 0;
        var bb = 60 + (base * 100) / 255;
        // Star sparkle
        if (random(300) < 3) {
            rr = 200 + random(55);
            gg = 200 + random(55);
            bb = 255;
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Neon (bright saturated color bands) ---
// 中文：霓虹风格，高饱和彩色条带持续滚动
function styleNeon() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var hue = (_frame * 2 + i * 45) % 360;
        ledHsv(i, hue, 255, 255);
        i = i + 1;
    }
}

// --- Candlelight (warm flickering) ---
// 中文：烛光风格，暖黄橙色细碎抖动
var _candleLevel = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _candleTarget = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
var _candleDelay = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];

function styleCandlelight() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        if (_candleLevel[i] === undefined || _candleLevel[i] == 0) {
            _candleLevel[i] = 170 + random(20);
            _candleTarget[i] = _candleLevel[i];
            _candleDelay[i] = 1 + random(4);
        }
        if (_candleDelay[i] <= 0) {
            _candleDelay[i] = 2 + random(6);
            _candleTarget[i] = 150 + random(75);
            if (random(100) < 10) {
                _candleTarget[i] = 220 + random(20);
            }
        } else {
            _candleDelay[i] = _candleDelay[i] - 1;
        }
        if (_candleLevel[i] < _candleTarget[i]) {
            _candleLevel[i] = _candleLevel[i] + 4;
            if (_candleLevel[i] > _candleTarget[i]) { _candleLevel[i] = _candleTarget[i]; }
        } else if (_candleLevel[i] > _candleTarget[i]) {
            _candleLevel[i] = _candleLevel[i] - 3;
            if (_candleLevel[i] < _candleTarget[i]) { _candleLevel[i] = _candleTarget[i]; }
        }
        var flicker = _candleLevel[i];
        var warm = (sin255((_frame * 6 + i * 19) % 256) + 255) / 2;
        var rr = clamp(flicker + warm / 20, 0, 255);
        var gg = clamp((rr * 125) / 255 + 18, 0, 255);
        var bb = clamp((rr * 28) / 255, 0, 255);
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Moonlight (cool blue shimmer) ---
function styleMoonlight() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var mist = (sin255((_frame * 2 + i * 28) % 256) + 255) / 2;
        var sparkle = (sin255((_frame * 5 + i * 67) % 256) + 255) / 2;
        var rr = 8 + (mist * 25) / 255;
        var gg = 25 + (mist * 65) / 255;
        var bb = 80 + (mist * 120) / 255;
        if (sparkle > 230) {
            rr = clamp(rr + 20, 0, 255);
            gg = clamp(gg + 20, 0, 255);
            bb = clamp(bb + 25, 0, 255);
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Arcade (bold moving RGB bands) ---
function styleArcade() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var band = (_frame * 5 + i * 96) % 768;
        var glow = 170 + ((sin255((_frame * 6 + i * 14) % 256) + 255) * 60) / 255;
        var rr = (wheelRgbR(band) * glow) / 255;
        var gg = (wheelRgbG(band) * glow) / 255;
        var bb = (wheelRgbB(band) * glow) / 255;
        if (((_frame / 6) + i) % 7 == 0) {
            bb = clamp(bb + 40, 0, 255);
        }
        led(i, rr, gg, bb);
        i = i + 1;
    }
}

// --- Matrix (green digital rain) ---
var _matrixDrops = [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];

// 中文：矩阵风格，绿色数字雨般的短促落点
function styleMatrix() {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        if (_matrixDrops[i] === undefined) { _matrixDrops[i] = 0; }
        if (_matrixDrops[i] > 0) {
            var v = _matrixDrops[i];
            led(i, 0, v, (v * 30) / 255);
            _matrixDrops[i] = v - 15;
            if (_matrixDrops[i] < 0) { _matrixDrops[i] = 0; }
        } else {
            led(i, 0, 0, 0);
            if (random(40) < 2) {
                _matrixDrops[i] = 200 + random(55);
            }
        }
        i = i + 1;
    }
}

// --- Heartbeat (double pulse like a heart) ---
// 中文：心跳风格，双击式明暗脉冲
function styleHeartbeat(r, g, b) {
    var period = 90;
    var pos = _frame % period;
    var bright = 0;
    // First beat at 0-15
    if (pos < 8) { bright = pos * 32; }
    else if (pos < 16) { bright = (16 - pos) * 32; }
    // Second beat at 20-35
    else if (pos >= 20 && pos < 28) { bright = (pos - 20) * 32; }
    else if (pos >= 28 && pos < 36) { bright = (36 - pos) * 32; }
    if (bright > 255) { bright = 255; }
    if (bright < 0) { bright = 0; }
    fill((r * bright) / 255, (g * bright) / 255, (b * bright) / 255);
}

// --- Police (alternating red/blue flash) ---
// 中文：警灯风格，左右红蓝交替爆闪
function stylePolice() {
    var count = getLedCount();
    var half = count / 2;
    var fast = (_frame / 4) % 6;
    var leftOn = fast < 3;
    var i = 0;
    while (i < count) {
        if (i < half) {
            if (leftOn) { led(i, 255, 0, 0); } else { led(i, 0, 0, 0); }
        } else {
            if (leftOn) { led(i, 0, 0, 0); } else { led(i, 0, 0, 255); }
        }
        i = i + 1;
    }
}

// --- Christmas (red and green alternating with twinkle) ---
// 中文：圣诞风格，红绿交替并带轻微闪烁
function styleChristmas() {
    var count = getLedCount();
    var shift = (_frame / 30) % 2;
    var i = 0;
    while (i < count) {
        var group = (i + shift) % 2;
        var twinkle = 200 + random(55);
        if (group == 0) {
            led(i, twinkle, 0, 0);
        } else {
            led(i, 0, twinkle, 0);
        }
        i = i + 1;
    }
}

// --- Strobe (rapid full-brightness flash) ---
// 中文：频闪效果，整条灯带快速明灭
function effectStrobe(r, g, b, onFrames, offFrames) {
    onFrames = clamp(onFrames, 0, 2147483647);
    offFrames = clamp(offFrames, 0, 2147483647);
    var cycle = onFrames + offFrames;
    cycle = _atLeastOne(cycle);
    var pos = _frame % cycle;
    if (pos < onFrames) {
        fill(r, g, b);
    } else {
        clear();
    }
}

// --- Color wipe (fill from one end, then clear) ---
// 中文：颜色擦除，从一端铺满后再按相同方向退场
function effectColorWipe(r, g, b, speed) {
    var count = getLedCount();
    speed = _atLeastOne(speed);
    var cycle = count * 2;
    var pos = (_frame / speed) % cycle;
    var i = 0;
    while (i < count) {
        if (pos < count) {
            // Fill phase
            if (i <= pos) { led(i, r, g, b); } else { led(i, 0, 0, 0); }
        } else {
            // Clear phase
            var clearPos = pos - count;
            if (i <= clearPos) { led(i, 0, 0, 0); } else { led(i, r, g, b); }
        }
        i = i + 1;
    }
}

// --- Rainbow wave (rainbow + wave motion) ---
// 中文：彩虹波浪，颜色变化和亮度波动同时推进
function effectRainbowWave(speed, waveSpeed) {
    var count = getLedCount();
    var i = 0;
    while (i < count) {
        var hue = (_frame * speed + i * (360 / count)) % 360;
        var bright = sin255((_frame * waveSpeed + i * 30) % 256);
        bright = (bright + 255) / 2;
        ledHsv(i, hue, 255, bright);
        i = i + 1;
    }
}
