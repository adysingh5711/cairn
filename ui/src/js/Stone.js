.pragma library
// SVG path of a stone: a squashed superellipse in the box (x, y, w, h), four cubic arcs. k = 0.5523 is a circle; 0.62 is a softer square.
function path(x, y, w, h) {
    var k = 0.62, rx = w / 2, ry = h / 2, cx = x + rx, cy = y + ry, kx = k * rx, ky = k * ry
    return "M" + x + " " + cy + " C" + x + " " + (cy - ky) + " " + (cx - kx) + " " + y + " " + cx + " " + y
        + " C" + (cx + kx) + " " + y + " " + (x + w) + " " + (cy - ky) + " " + (x + w) + " " + cy
        + " C" + (x + w) + " " + (cy + ky) + " " + (cx + kx) + " " + (y + h) + " " + cx + " " + (y + h)
        + " C" + (cx - kx) + " " + (y + h) + " " + x + " " + (cy + ky) + " " + x + " " + cy + " Z"
}
