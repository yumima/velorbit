class_name LogoSpinner
extends Control
## Velorbit's mark riding: its wheels' spokes turn while Velorbit prepares something that takes
## a while, such as importing a route or building a course's world. It keeps turning through
## the stretches where no count moves, so the wait does not look frozen. It only turns while it
## is on screen.

## Seconds for one turn of the wheels.
const TURN_S: float = 0.9
## Three spokes look the same every third of a turn, so the pictures cover that much.
const SPOKES: int = 3
## Pictures per third of a turn, drawn once per size and shared by every spinner.
const FRAMES: int = 12
## The spokes' angle in the mark as drawn, in degrees.
const REST_DEG: float = 0.0
## The mark's square, in its own units.
const VIEW: float = 512.0
## The mark (assets/brand/velorbit-logo-dark.svg), its spokes turned ANGLE degrees. Written by
## scripts/brand/velorbit.py: change the mark there.
const SVG: String = (
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" role="img" aria-labell'
	+ 'edby="title"><title id="title">velo^orbit</title><path d="M222.74 269.01 A72.31 72.31 '
	+ '0 1 1 78.13 269.01 A72.31 72.31 0 1 1 222.74 269.01" fill="none" stroke="#2EB0FF" st'
	+ 'roke-width="23.14" stroke-linecap="round" stroke-linejoin="round"/><path d="M433.87 '
	+ '269.01 A72.31 72.31 0 1 1 289.26 269.01 A72.31 72.31 0 1 1 433.87 269.01" fill="none'
	+ '" stroke="#2EB0FF" stroke-width="23.14" stroke-linecap="round" stroke-linejoin="roun'
	+ 'd"/><g transform="rotate(ANGLE 361.57 269.01)"><path d="M361.57 269.01 L361.57 209.7'
	+ '2 M361.57 269.01 L412.91 298.66 M361.57 269.01 L310.22 298.66" fill="none" stroke="#'
	+ 'F2F4F7" stroke-width="12.15" stroke-linecap="round"/></g><g transform="rotate(ANGLE '
	+ '150.43 269.01)"><path d="M150.43 269.01 L150.43 209.72 M150.43 269.01 L201.78 298.66'
	+ ' M150.43 269.01 L99.09 298.66" fill="none" stroke="#F2F4F7" stroke-width="12.15" str'
	+ 'oke-linecap="round"/></g><path d="M150.43 269.01 L247.55 279.14 L220.11 188.03 L150.'
	+ '43 269.01" fill="none" stroke="#2EB0FF" stroke-width="17.35" stroke-linecap="round" '
	+ 'stroke-linejoin="round"/><path d="M220.11 188.03 L327.78 188.03 L247.55 279.14" fill'
	+ '="none" stroke="#2EB0FF" stroke-width="17.35" stroke-linecap="round" stroke-linejoin'
	+ '="round"/><path d="M327.78 188.03 L361.57 269.01" fill="none" stroke="#2EB0FF" strok'
	+ 'e-width="17.35" stroke-linecap="round" stroke-linejoin="round"/><path d="M220.11 188'
	+ '.03 L213.77 170.68" fill="none" stroke="#2EB0FF" stroke-width="17.35" stroke-linecap'
	+ '="round" stroke-linejoin="round"/><path d="M194.97 170.68 L229.68 170.68" fill="none'
	+ '" stroke="#2EB0FF" stroke-width="17.35" stroke-linecap="round" stroke-linejoin="roun'
	+ 'd"/><path d="M327.78 188.03 L332.01 167.79 L349.36 164.9" fill="none" stroke="#2EB0F'
	+ 'F" stroke-width="17.35" stroke-linecap="round" stroke-linejoin="round"/><path d="M24'
	+ '7.55 279.14 h0" fill="none" stroke="#2EB0FF" stroke-width="32.97" stroke-linecap="ro'
	+ 'und" stroke-linejoin="round"/><path d="M150.43 269.01 h0" fill="none" stroke="#2EB0F'
	+ 'F" stroke-width="22.56" stroke-linecap="round" stroke-linejoin="round"/><path d="M36'
	+ '1.57 269.01 h0" fill="none" stroke="#2EB0FF" stroke-width="22.56" stroke-linecap="ro'
	+ 'und" stroke-linejoin="round"/></svg>'
)
## Drawn larger than shown, so the mark stays sharp when the interface is scaled up.
const OVERSAMPLE: float = 2.0

## The pictures of a turn by their size in pixels, drawn as they are first needed.
static var _frames: Dictionary[int, Array] = {}

var _turn: float = 0.0


func _init(diameter: float = 32.0) -> void:
	custom_minimum_size = Vector2(diameter, diameter)
	mouse_filter = Control.MOUSE_FILTER_IGNORE


func _ready() -> void:
	set_process(is_visible_in_tree())


func _notification(what: int) -> void:
	if what == NOTIFICATION_VISIBILITY_CHANGED:
		set_process(is_visible_in_tree())


func _process(delta: float) -> void:
	var frame: int = _frame()
	_turn = fmod(_turn + delta * SPOKES / TURN_S, 1.0)
	if _frame() != frame:
		queue_redraw()


func _draw() -> void:
	var side: float = minf(size.x, size.y)
	var picture: Texture2D = frame_texture(roundi(side * OVERSAMPLE), _frame())
	draw_texture_rect(
		picture, Rect2((size - Vector2(side, side)) / 2.0, Vector2(side, side)), false
	)


## The mark with its spokes turned `frame` of `FRAMES` steps on, `pixels` square.
static func frame_texture(pixels: int, frame: int) -> Texture2D:
	if not _frames.has(pixels):
		var empty: Array[Texture2D] = []
		empty.resize(FRAMES)
		_frames[pixels] = empty
	var pictures: Array = _frames[pixels]
	if pictures[frame] == null:
		pictures[frame] = _render(pixels, REST_DEG + 360.0 / SPOKES * frame / FRAMES)
	return pictures[frame]


## The mark's drawing with its spokes at `degrees`.
static func svg(degrees: float) -> String:
	return SVG.replace("ANGLE", "%.2f" % degrees)


static func _render(pixels: int, degrees: float) -> Texture2D:
	var image: Image = Image.new()
	image.load_svg_from_string(svg(degrees), maxf(pixels, 1) / VIEW)
	return ImageTexture.create_from_image(image)


func _frame() -> int:
	return int(_turn * FRAMES) % FRAMES
