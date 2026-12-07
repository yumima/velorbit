class_name NoGpsDialog
extends AcceptDialog
## A video without GPS cannot become a course by itself (R17): what to do instead, which is to
## add it to the course of its GPX route.

# i18n-begin
const STEPS: Array[String] = [
	"%s has no GPS, so it cannot become a course by itself.",
	"1. Import the GPX route of the ride shown in the video.",
	"2. Open that course.",
	"3. Press the pencil beside its name, then Add video…, and place the route in the video.",
]
# i18n-end


func _init() -> void:
	title = tr("Video without GPS")
	dialog_autowrap = true
	min_size = Vector2i(560, 0)


## Explains what to do with `file`.
func explain(file: String) -> void:
	dialog_text = steps(file)
	popup_centered()


## What to do with the video `file`: it rides on the course of its GPX route.
static func steps(file: String) -> String:
	var lines: PackedStringArray = PackedStringArray()
	for line: String in STEPS:
		lines.append(TranslationServer.translate(line))
	lines[0] = lines[0] % file
	return "\n\n".join(lines)
