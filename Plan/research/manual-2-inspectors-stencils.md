# OmniGraffle 7 manual inventory, part 2: Inspectors, Stencils, Workspaces, Presentation Mode

Source: `manual.txt` lines 2827-4341 (chapters "Working With the Inspectors", "Using, Curating, and Creating Stencils", "Using and Creating Custom Workspaces", "Using OmniGraffle in Presentation Mode"). All of those lines were read.

Conventions used here:

- **[PRO]** = the manual explicitly labels the item as requiring OmniGraffle Pro. **[STD]** = not labelled PRO (available in Standard as far as this text says).
- "NOT STATED" = the manual shows the control only in a screenshot or names it without enumerating options, ranges, defaults or units. These are gaps to fill from another source (the app itself, the file format), not things to guess.
- "AMBIGUOUS" = the manual's wording is unclear or self-contradictory; the reading I think is intended is given, flagged as inference.
- `(L1234)` = line number in manual.txt, for checking.

---

## 1. Inspector framework (general behaviour)

### 1.1 Structure

- Inspectors live in a sidebar on the right of the window. (L2829)
- Five tabs along the top, in this order (L2833-2841):
  1. Object inspectors (style objects on the canvas). Shortcut Command-1. Also shown automatically when any object on the canvas is selected (L2900).
  2. Properties inspectors (object properties). Command-2.
  3. Canvas inspectors (canvas, units, alignment grid). Command-3.
  4. Document inspectors (how the file is saved, printer margins, document metadata). Command-4.
  5. Stencil Browser (not an inspector; lives in the same tab strip by default).
- Show/hide the whole sidebar: toolbar Inspect button, or menu Inspectors > Hide/Show Inspectors (Shift-Command-I). (L2831)
- Each tab holds a vertical series of collapsible inspector panes with a title and disclosure triangle. (L2851-2853)
  - Click the disclosure triangle: open/close that pane.
  - Option-click: open that pane and close all others.
  - Shift-click: open or close all panes.
- Preference: OmniGraffle > Preferences > General > Inspectors > "Hide inspectors that don't apply" (only show panes relevant to the selection). (L2857)
- A "Style Tray" sits in a bottom bar beneath the inspectors (see 2.11).

### 1.2 Input conventions that apply to every inspector

- Numeric text fields: Up/Down arrow keys increment/decrement the value. (L2873) Step size NOT STATED.
- Measurement fields display values in the current ruler units (Units inspector). (L2888)
- A value may be typed with any unit the ruler supports (examples given: in, cm, px, miles, kilometers); it is converted to the canvas ruler unit on commit. Example: ruler in inches, typing `2.54 cm` gives `1 in`. (L2888, L2896)
- Simple arithmetic in fields: `+`, `-`, `*`, `/`, with parentheses. Example `(2+2)*25` gives 100. Mixed units allowed inside the expression: `(2in+2cm)*25`. Unit-less numbers take the Units inspector's unit. (L2891-2894)
- Width/Height fields also accept percentages (L3253). What the percentage is relative to is NOT STATED (presumably the current value).
- Conversion fact stated: 2 cm = 56.6929 px, i.e. 1 px = 1 pt = 1/72 inch. (L3253)
- Commit is on Tab or Return. (L3253)
- Multiple selection with differing values: the field shows two hyphens `--`. (L3248, L3251)
- Colour drag and drop: any colour swatch in the Colors window can be dragged onto an object on the canvas or onto an inspector colour control. When dropped on an object the drop target can be the object's fill, stroke, or text (label) colour. (L2885)
- Rotation dials: click and spin; after clicking, dragging the pointer further from the dial gives finer precision. (L2875)
- Multi-Touch (preference OmniGraffle > Preferences > Multi-Touch): two-finger rotate gesture rotates the selected object; a blue angle indicator is drawn inside the object and a small popover shows the angle in degrees. (L2878-2882)

---

## 2. Object inspectors (tab 1, Command-1)

Order implied by the Style Tray and the chapter: Fill, Stroke, Shadow, Shape, Line, Image, Font, Text Position, Geometry, Alignment.

### 2.1 Fill inspector [STD, with two PRO controls] (L2902-2953)

Applies to: the inside of selected shapes. The inspector's controls change with the Fill Type.

| Control | Options / range | Default | Effect |
|---|---|---|---|
| Fill Type (pop-up) | "nine fill types": **Solid, Linear Gradient, Radial Gradient, Double Linear Gradient, Double Radial Gradient, Stipple, Marker, Squiggle, Plastic**; plus **No Fill** (a tenth menu entry, for transparency) | NOT STATED | Chooses how the shape interior is painted |
| Fill Color (colour well + pop-up arrows) | Arrows give one of **12 preset colours**; clicking the well opens the system Colors palette (arbitrary colour, including alpha presumably; alpha NOT STATED here) | NOT STATED | Primary fill colour |
| Default swatch rows (Solid only) | Larger swatches along the top running black to white through greys; smaller colour swatches underneath | fixed default palette | Click to apply |
| Color Swatches palette | Click, or drag onto canvas objects or any colour target. Customisable: drag a colour from a colour well (or another colour drag source such as the style well in the bottom toolbar) onto a palette slot. Context menu on a slot: **Restore Default Color** | default palette | Quick colour application; palette is user state, not document state (inferred; NOT STATED where it is stored) |
| Gradient colour wells | Two or three wells, depending on gradient type ("two or three color wells become available"). Inference: plain Linear/Radial = 2 colours, Double Linear/Double Radial = 3 colours | NOT STATED | Colours blended |
| Swap button | Between the colour wells, available for Linear Gradient and Radial Gradient | - | Exchanges the two colours |
| Gradient Midpoint slider | Next to the colour wells; range NOT STATED | NOT STATED | Moves the blend midpoint |
| Gradient rotation | Degrees field plus circular dial. Active for "one of the Linear Gradient fills" (Linear and Double Linear) | NOT STATED | Angle of the gradient |
| Blend position (crosshair control) | Active for radial gradients; drag crosshair | NOT STATED | Moves the centre of the radial gradient |
| Pattern fill | In the Colors window opened from the Fill Color well, the right-hand tab "Pattern Palette" offers patterns | - | A pattern can be used as the fill "colour". The set of patterns is NOT STATED |
| **[PRO]** Blending Mode pop-up (also called "Fill Blend Type") | Default **No Effect**. Other modes NOT STATED (not enumerated) | No Effect | How this object's fill blends with objects on the same canvas |
| **[PRO]** Distortion Effect Type pop-up | **Blur, Pixelate, Magnify** (plus, implicitly, none) | NOT STATED (implicitly none) | Filters what is behind the object, e.g. Magnify over an image acts as a magnifying glass. Effect strength parameters NOT STATED |

Notes:
- Stipple, Marker, Squiggle and Plastic are named but their parameters are not described in this range.
- The same fill model applies to the canvas background (Canvas Fill inspector, 4.2).

### 2.2 Stroke inspector [STD] (L2955-2976)

Applies to: selected connection lines, and the outline of selected shapes.

| Control | Options / range | Effect |
|---|---|---|
| Stroke type (drop-down) | **No Stroke, Single Stroke, Double Stroke, Freehand Stroke, Plastic Stroke, Inner Stroke, Outer Stroke** | Kind of stroke. Inner/Outer presumably draw wholly inside/outside the path (semantics NOT STATED) |
| Colour well | any colour | Stroke colour |
| Thickness (field, arrow keys) | number; range and unit NOT STATED | Stroke width |
| Stroke Pattern (pop-up, left) | **25 patterns** "ranging from solid, to dashed, to dotted, and everything in between". Individual dash arrays NOT STATED | Dash pattern. Not available for Plastic Stroke |
| Corner style (centre segmented control) | **Miter** (sharp), **Round** (soft), **Bevel** (cut-off) | Line join. Not available for Plastic Stroke |
| End style (right segmented control) | **Butt** (cut perpendicular at the endpoint), **Round**, **Square** (both extend past the endpoint by an amount based on stroke width) | Line cap. Not available for Plastic Stroke |

Plastic Stroke replaces the pattern/join/cap row with:

| Control | Effect |
|---|---|
| Stroke colour well | base colour |
| Highlight colour well | highlight colour |
| Highlight angle wheel (left) | "lighting" angle of the highlight |
| Slider (right) | flatter vs more height |

Defaults for all of the above NOT STATED. Freehand Stroke and Double Stroke parameters NOT STATED.

### 2.3 Shadow inspector [STD] (L2978-2987)

| Control | Options / range | Effect |
|---|---|---|
| Shadow mode (pop-up) | Four states described (exact menu wording NOT STATED): no shadow; shadow **in front of** objects on the same layer; shadow **behind** objects on the same layer; **inner shadow** | "In front of" mode: the shadow is drawn in normal z-order, so it falls on objects lower in the stack and stacking order matters. "Behind" mode: shadow drawn beneath all objects on the same layer |
| Blur (field, arrow keys) | number; range/unit NOT STATED | Sharp vs blurry |
| Colour well | any colour; "partially transparent black tends to work best" | Shadow colour, with alpha |
| Offset (crosshair control plus offset fields) | two numbers (x and y; inferred from "offset fields", plural) | Distance the shadow falls from the object |

Applies to "selected objects" (so shapes and lines; groups NOT STATED).

### 2.4 Shape inspector [STD, combination buttons PRO] (L2989-3031)

| Control | Options / range | Effect |
|---|---|---|
| Shape menu, opening the **Shape Popover** | All built-in shapes plus any custom shapes the user has created. Contains a "Common Shapes" section and, under it, a row of five **Adjustable** shapes. The full list of built-in shape names is NOT STATED in this range | Replaces the selected object's shape (e.g. rectangle to circle) |
| Corner Radius (field) | number; 0 = perfectly pointy corners. Max and unit NOT STATED | Rounds the shape's corners |
| **[PRO]** Shape combination buttons (multiple shapes selected) | **Combine Shapes** (union), **Intersect Shapes**, **Subtract Shapes**, **Uncombine Shapes** | Boolean path operations producing custom shapes; Uncombine reverses. Which operand is subtracted from which is NOT STATED |

Adjustable shapes (each has "Blue Adjustment Handles" on canvas):

| Shape | Handles | What the handles change |
|---|---|---|
| Adjustable Arrow | 1 | size/shape of the arrowhead |
| Adjustable Double Arrow | 1 | size/shape of the arrowheads |
| Adjustable Arc | 2 | start and end angle (degrees of arc). Shift while dragging snaps to 15-degree increments |
| Adjustable Wedge | 2 | same as Arc; fillable; used for (exploded) pie charts |
| Adjustable Star | 2 | pointiness of the points (inner radius), and number of points |

Custom shapes: user-created shapes appear in the popover (how they are created/saved is outside this range).

### 2.5 Line inspector [STD] (L3033-3071)

| Control | Options / range | Effect |
|---|---|---|
| Line type (pop-up at top) | **Straight** (shortest path between points), **Curved** (turns smoothly to pass through each point), **Orthogonal** (always horizontal or vertical segments), **Bezier** (control points adjustable with the selection tool) | Routing of the line from source to destination through its points |
| Tail arrowhead (pop-up, one side) | list of line-ending styles; NOT STATED (not enumerated) | Appearance of the tail (source) end |
| Head arrowhead (pop-up, other side) | same list; NOT STATED | Appearance of the head (destination) end |
| Reverse button | - | Swaps the line's source and destination points |
| Tail size field, Head size field (below each menu) | number; range/unit NOT STATED | Size of each line ending independently |
| Curve radius field (middle; Orthogonal only) | number | Rounds the corners of an orthogonal line |
| Line Hops (pop-up) | Only two option names appear in the text: **Round hops over**, **Round hops under**. The complete list (a no-hop option and other shapes are implied by "Round ...") is NOT STATED | What the line does where it crosses, or is crossed by, another line |

Line hop semantics (L3048-3065):
- All objects and lines on one layer share one stacking order; first drawn is at the bottom.
- Example: Line 3 is below Line 5. With "Round hops over" applied to both, the upper line (5) hops over the lower line (3). With "Round hops under", the lower line (3) loops underneath the upper line (5).
- AMBIGUOUS: the manual's pronoun use is muddled ("Line 5 hops over Line 3 because it is lower in the stack"). Reading intended: "over" styles draw the hop on the line that is higher in z-order; "under" styles draw it on the line that is lower. Whether a hop is drawn when only one of the two crossing lines has the setting is NOT STATED ("crosses (or is crossed by)" suggests a single line's setting is enough).
- Z-order is changed with Arrange > Bring to Front (Shift-Command-F), Bring Forward (Option-Command-F), Send to Back (Shift-Command-B), Send Backward (Option-Command-B).

The Stroke inspector (2.2) supplies colour, thickness, dash, join and cap for lines. Line labels: see Geometry (2.9) and Connections (3.1).

### 2.6 Image inspector [STD] (L3073-3155)

Applies to: an image placed inside a shape (image fill of a shape), or an image dragged directly to the canvas (which is therefore a shape with an image).

| Control | Options / range | Effect |
|---|---|---|
| Set Image (button, with image well) | File chooser. Its Options section offers **Include image in document** (embed) or **Link to image file** (store an alias; needs the file locally) | Places an image in the selected shape |
| Missing-link alert | Shown on open when a linked file cannot be found; shows file name and linked path so the user can relocate/re-link | - |
| Gear menu (linked images) | **Reveal in Finder**; **Embed in Document** (copies the file into the document); **Edit LinkBack Item** (macOS LinkBack; not relevant on Linux) | - |
| Remove (button, appears once an image is set) | - | Removes the image |
| Opacity slider | range NOT STATED (0-100% implied) | Image opacity |
| Placement (3 buttons) | **Natural size** (left; called "Manually Size" in the Background Image inspector), **Stretch to fit** the shape's dimensions (centre), **Tile** within the shape (right) | Image sizing mode |
| Positioning offsets (two fields, horizontal and vertical) | positive or negative **percentage**; also set by dragging the image within the image well. Enabled only in natural-size mode | Which part of the image shows / where it sits in the shape |
| Zoom (percentage field plus slider) | percentage; range NOT STATED. Available in natural-size and tile modes, disabled when stretching | Image scale |
| Scale values (width and height) | two numbers | Scale of the image per axis. AMBIGUOUS whether these are the same control as "zoom" or separate fields; the text mentions both a zoom percentage/slider and "Scale values for the image's width and height" in the masking context. The Background Image inspector describes a 2x2 grid: from left, from top, sized horizontally, sized vertically, which suggests offset-x, offset-y, scale-x, scale-y |
| Mask (toggle button) | on/off editing mode | See below |

Mask editing mode (L3113-3135):
- Puts a Masking Shape with an inner grid on top of the image, and opaque corner brackets joined by lines outside the mask for resizing the image itself.
- Default Masking Shape is a rectangle; any other shape can be chosen from the Shape Popover (so the mask is the host shape's geometry).
- Drag the mask's bounding-box handles to resize the mask; drag the outer image handles to resize the image.
- Drag the image on the canvas, or in the image well, to reposition it within the mask.
- Shift = proportional resize; Option-Shift = proportional resize about the centre point (for mask or image).
- Offset fields (h/v) and Scale fields (w/h) can be typed.
- Click Mask again to hide the handles. Net effect: a crop.

Read-only metadata list at the bottom: **Kind** (file type), **Image Size** (original pixel dimensions), **Visible Size** (displayed dimensions in pixels), **Resolution** (DPI of the original), **File Size**, **Color Space**.

### 2.7 Font inspector [STD] (L3157-3173)

| Control | Options / range | Default | Effect |
|---|---|---|---|
| Font Family (menu) | any installed font; also an entry to open the system Fonts panel | NOT STATED | Font family |
| Size (field) | point size | NOT STATED | Text size |
| Typeface (menu) | the faces available in the chosen family (e.g. regular/bold/italic) | - | Face/style |
| Colour well | any colour | NOT STATED | Text colour |
| Kerning | number (space between characters); range NOT STATED | - | Kerning |
| Auto-kern (checkbox) | on/off | **on** | Use the font's automatic kerning |
| Leading | number (space between lines); range NOT STATED | - | Line spacing |

Object Data notes are rich text and can use the same font styles (3.3), so text is attributed/rich text, with per-run styling implied.

### 2.8 Text Position inspector [STD, offsets/rotation PRO] (L3175-3221)

| Control | Options | Default | Effect |
|---|---|---|---|
| Vertical Text Alignment (3 buttons) | **Top, Middle, Bottom** | NOT STATED | Vertical placement of text within the shape |
| Horizontal Text Alignment (4 buttons) | **Left, Center, Right, Justify** | NOT STATED | Paragraph alignment |
| Text Positioning (5 buttons) | 1. **Fill the shape with the text** (text flows within the shape's outline); 2. **Overflow** (text may extend outside the shape); 3. **Crop / clip** text that does not fit inside the shape; 4. **Resize the shape to fit the text**; 5. **Text follows the shape's path** (text drawn along the border; the farthest-right button) | NOT STATED | How text relates to the shape |
| Wrap to Shape (checkbox) | on/off | NOT STATED | Limits the text's width to the shape's width (i.e. wraps lines at the shape width; off means text does not wrap unless there are explicit line breaks - the "off" behaviour is inference) |

- Resize-to-fit rule: the shape is then manually resizable only horizontally; its height follows the text. (L3192)
- Text on a shape's path: double-click the shape, type, then choose "Text Follows Shape's Path". (L3199)

**[PRO]** additional controls (L3205-3221):

| Control | Options | Default | Effect |
|---|---|---|---|
| Use default offsets (checkbox) | on/off | **on** | When off, the four fields below define a custom text box |
| Text Offset from Left | number | - | Text box position from the object's left edge |
| Text Offset from Top | number | - | Text box position from the object's top edge |
| Width | number | - | Text box width |
| Height | number | - | Text box height |
| Text rotation mode | **Relative** / **Absolute** | **Relative** | Relative: text keeps its position relative to the object when the object rotates (rotates with it). Absolute: text is rotated independently of its bounding object |
| Text rotation (field plus dial) | degrees | NOT STATED | Rotation of the text |

Units of the four offset fields (points vs percentage of the shape) are NOT STATED. Text margins/padding ("side margin", "top/bottom margin") are NOT mentioned anywhere in this range; the only text inset controls described are the four PRO fields above.

### 2.9 Geometry inspector [STD] (L3223-3273)

| Control | Options | Default | Effect |
|---|---|---|---|
| Scaling pop-up | **No Scaling**; **Maintain Aspect Ratio**; and three further aspect-related options: **Scale Stroke**, **Scale Font**, **Scale Stroke and Font** | **No Scaling** | Maintain Aspect Ratio: resizing is proportional. Scale Stroke: stroke thickness scales proportionally on resize. Scale Font: text inside scales with the object. Scale Stroke and Font: both. AMBIGUOUS whether the three "Scale ..." options are mutually exclusive alternatives that imply aspect lock, or sub-toggles under Maintain Aspect Ratio; the text nests them under it, and the stencil tips (L4140) say "Once Maintain Aspect Ratio has been enabled, you can also choose to scale the stencil's contents, including the stroke and text" - so model as: aspect-lock flag plus scale-stroke flag plus scale-font flag, the latter two only meaningful when aspect lock is on |
| X, Y fields | distance from the canvas origin (Units inspector) to a reference point on the object | reference = upper-left corner | Typing moves the object |
| Reference-point toggle (blue arrow buttons next to X and Y) | three states shown: **upper-left corner**; **centre** (text says "top- or left-center", figure caption says "Measuring to the center of the object" - AMBIGUOUS, possibly X and Y toggle independently between min / mid / max); **bottom-right corner** | upper-left | Changes which point of the object the X/Y fields report. Whether this is per-object, per-document or UI state is NOT STATED (most likely UI state) |
| Width, Height fields | any unit or percentage; converted to ruler units | - | Resizes the object |
| Rotation (field plus dial) | degrees; object revolves around its centre point | 0 | Rotates |
| Flip buttons | **Flip horizontal**, **Flip vertical** | off | Mirrors the object |

Line label controls (active when a line label is selected) (L3259-3265):

| Control | Options | Effect |
|---|---|---|
| Label Horizontal Position (slider, top) | along the line; range NOT STATED (0..1 fraction implied) | Position of the label along the line's length |
| Label Orientation (pop-up) | **Horizontal, Vertical, Parallel, Perpendicular, Independent, Follows Path** | Orientation of label text relative to the line. Follows Path = text set along the line's path |
| Label Vertical Position (slider, bottom) | above the line .. below the line, or in between | Perpendicular offset of the label from the line |

Text on a line's path: Text tool, click the line to add a label, type, choose Follows Path. (L3269)

### 2.10 Alignment inspector [STD] (L3275-3341)

Top-level mode switch: **Align to Shape** / **Align to Canvas**.

"Eight buttons" = six align plus two spread:

| Button | Align to Shape (reference = first-selected object, the default) | Align to Shape, "align to selection" preference | Align to Canvas |
|---|---|---|---|
| Align top | top edges to the reference object's top | top edge of the uppermost object | top edge of canvas |
| Align "horizontal center" (the middle button of the top/bottom group; i.e. centres on a common horizontal line) | to the reference object's centre | "horizontal center of the uppermost object" | horizontal centre of canvas |
| Align bottom | bottom edges | bottom edge of the lowermost object | bottom edge of canvas |
| Align left | left edges | left edge of the leftmost object | left edge of canvas |
| Align "vertical center" (middle button of the left/right group; centres on a common vertical line) | to the reference object's centre | "horizontal center of the leftmost object" (sic) | vertical centre of canvas |
| Align right | right edges | right edge of the rightmost object | right edge of canvas |
| Spread vertically | evenly distribute, keeping the top and bottom objects fixed | same | evenly between top and bottom canvas edges |
| Spread horizontally | evenly distribute, keeping the leftmost and rightmost objects fixed | same | evenly between left and right canvas edges |

- AMBIGUOUS: the manual's "horizontal center"/"vertical center" naming is inconsistent (it uses "horizontal center" for the button grouped with top/bottom, and in the align-to-selection list describes "align vertical center" as aligning "along the horizontal center of the leftmost object"). Implement the conventional six: top, middle, bottom, left, centre, right.
- Selection order matters: in the default mode the first object selected is the anchor; others move to it. Requires the selection to be an ordered list. (L3284)
- Preference (Canvas Preferences): Align to Shape default behaviour = align to first object, or align to the selection. (L3300)
- Whether "spread" equalises gaps or centres is NOT STATED ("spreads ... evenly").

Grid alignment buttons (right side) (L3328-3333):
- **Align to grid center**: aligns selected objects to the grid's centre.
- **Align to grid edge**: aligns selected objects to the grid's edge.
- (Precise semantics NOT STATED; intended for grid layouts and pixel art.)

Spacing (bottom) (L3335-3341):
- One numeric field (spacing value) plus two buttons: **horizontal spacing** and **vertical spacing**. Enter a value, click a button: sets the gap between the selected objects on that axis to that value. Needs at least two objects selected.

Not present in this inspector according to this range: "make same size" and "size to fit" operations. The only size-to-fit behaviour in this range is the Text Position "resize the shape to fit the text" mode.

### 2.11 Style Tray [STD] (L3343-3360)

- Location: bottom bar beneath the inspectors.
- A row of Style Swatches ("chits") summarising the styles of the current selection, left to right: **Summary (All Styles), Fill, Stroke, Image, Shadow, Shape, Font, Text Position**.
- Drag a swatch onto an object on the canvas to apply that style facet (or all of them for Summary).
- Swatches can also be dropped on items in the left sidebar's Outline or Layers tabs.
- Elsewhere called "the style well in the bottom toolbar" and usable as a colour drag source for the swatch palette. (L2921)
- Implication: object style must be decomposable into exactly these seven independently copyable facets.

---

## 3. Properties inspectors (tab 2, Command-2)

### 3.1 Connections inspector [STD] (L3366-3411)

Two tabs: **Lines** and **Other Objects**.

Lines tab (for lines drawn with the Line tool):

| Checkbox | Effect | Default |
|---|---|---|
| Allow connections from lines | Other lines may connect to this line (line-to-line connection). Turn off when sketching freehand with lines | NOT STATED |
| Allow connections to other objects | Whether this line may take an object as its source or destination. Off = the line cannot attach to objects | NOT STATED |
| Allow shapes to become labels | Whether a shape dragged onto the line becomes a line label (a shape used as the label background). Off = cannot; existing labels stay attached | NOT STATED |
| Route from object centers | Whether connecting lines route to/from the object's centre point, or use Magnet positions | NOT STATED |

Other Objects tab (for shapes, groups, tables):

| Control | Options | Default | Effect |
|---|---|---|---|
| Allow connections from lines (checkbox) | on/off | NOT STATED (on implied) | Off = lines cannot use the object as source or destination |
| Group/table connection target (shown for a group or table) | connect to **objects in the group**, or **only to the group as a whole** | NOT STATED | Where lines attach for a group. Exact control wording NOT STATED |
| Magnet Positions (pop-up of presets) | **No magnets** (default); **cardinal directions (North, South, East, West)**; **magnets on each vertex (corner)**; **N magnets on each side** for several values of N (which values are listed is NOT STATED). Hold Shift while choosing a second per-side number to add it to the current one; maximum **10 magnets per side** | No magnets | Magnets are points on a shape that attract connection lines. Custom magnets can also be placed with the Magnet tool (other chapter) |
| Rank (pop-up) | **Default Object Ranking** (rank decided from the object's original position in the hierarchy); **Minimum Rank** (peer of the top level); **Maximum Rank** (peer of the bottom level); **Same Rank** (selected objects end up on the same level; only offered when multiple objects are selected) | Default Object Ranking | Constraint consumed by Diagram Layout (hierarchical). Does not change relationships between objects, though the outline may appear to shift |

Notes:
- Same Rank is a constraint over a set of objects, so it needs a shared rank-group identifier, not just a per-object enum.
- Lines have a source and a destination, each optionally attached to an object (or to another line).
- A shape can be a line label; labels are attached to a line and positioned by the Geometry label controls (2.9).

### 3.2 Action inspector [PRO] (L3413-3456)

Defines what happens when the object is clicked with the **Action Browse Tool** (toolbar; a pointing-hand icon), and in Presentation Mode. One action per object. Action type options:

| Action | Parameters | Notes |
|---|---|---|
| **Does Nothing** | - | Default |
| **Open a URL** | URL or file path string | Web URLs open in the default browser; files in their default app. An **Open** button tests it |
| **Open a File** | chosen file (absolute path) | Opens in its default app. Paths are absolute. **Open** button tests it |
| **Run AppleScript** | script text | `self` refers to the clicked object. Buttons: **Check Syntax**, **Run Script**. Runs on click in Presentation Mode. (macOS-only; a clone needs a substitute or may omit it) |
| **Run Automation Action** | an Omni Automation Plug-In (JavaScript) chosen from the Automation menu, then an Action within that plug-in | - |
| **Jump to** | a canvas plus a location type (pop-up above a canvas preview): **Highlight an Object** (target object id); **Center on a Point** (point); **Zoom to Display a Rectangle** (rect); **Switch to the Previous Canvas**; **Switch to the Next Canvas**; **Switch to a Specific Canvas** (canvas chosen from a Canvas pop-up) | Some types show a canvas preview in which the user clicks or drags to choose the object, point or rectangle |
| **Show or Hide Layers** | for any layer of the current canvas, one of **Show / Hide / Toggle** | Per-layer list of visibility operations. Scope is "the current canvas" only |

Objects with an action show an "Action badge"/link badge in Presentation Mode (preference; see 8.3).

### 3.3 Object Data inspector [PRO] (L3458-3469, L4102, L4108)

| Control | Type | Effect |
|---|---|---|
| Name field | plain text | Object name. Mentioned at L4102 ("name stencils in the Object Data inspector's Name field"). Used as the stencil name in the Stencil Browser |
| Notes field (large text area) | **Rich Text** (font styles and colours) | Note text for the object; used as the stencil description. Shown in a help tag (tooltip) when the pointer hovers over the object on the canvas |
| Custom data table | rows of **Data Key / Data Value** (strings). Add: click the placeholder row or the plus button. Delete: the 'x' button on the row | Arbitrary user key/value pairs; no effect on behaviour. Displayed as optional metadata in the Stencil Browser list view |

All of it is exposed to macOS Spotlight (i.e. should be indexable/searchable). Although editing is PRO, the data model must hold name, note and key/value data for every object.

---

## 4. Canvas inspectors (tab 3, Command-3)

Target: the current or selected canvas(es) (select a canvas by clicking its preview in the left sidebar).

### 4.1 Canvas Size inspector [STD, one PRO control] (L3475-3538)

Canvas mode (three choices): **Fixed**, **Flexible**, **Infinite**.

| Mode | Controls | Behaviour |
|---|---|---|
| Fixed | Width, Height (fields with stepper arrows) | Canvas is exactly the given size |
| Flexible | Width, Height, and four **Autosizing Switches** (top, bottom, left, right; drawn on the four sides of a box) | Canvas expands or collapses to the extent of the objects on it, in each enabled direction. Editing Width after the switches are set turns off the left and right switches; editing Height turns off the top and bottom switches. Typical use: fix the width and autosize up and/or down, or fix the height and autosize left and/or right |
| Infinite | Width and Height not adjustable | Extends infinitely in all directions; ruler origin is a base point and coordinates run negative to positive (L3597) |

Additional options:

| Control | Options | Default | Effect |
|---|---|---|---|
| Show page breaks (checkbox) | on/off | NOT STATED | Draws lines showing how the canvas will be split across printed pages |
| Size uses printer pages (checkbox) | on/off | NOT STATED | Canvas size is derived from the paper size in Print Setup (File > Print Setup, Shift-Command-P), i.e. the canvas is sized in whole pages |
| Canvas Scroll Margin (field) | percentage; at 100% the entire canvas can scroll out of view | NOT STATED | Extra scrollable area around the canvas |
| Orientation of pages | **Portrait**, **Landscape**, or **taken from Page Setup** | from Page Setup | Page orientation for this canvas |
| Print canvas on one page (checkbox) | on/off | NOT STATED | Scale the canvas up or down at print time to fit one sheet |
| **[PRO]** 100% zoom meaning | **One screen pixel** (1 unit = 1 device pixel); **One Apple point** (1 unit = 1 point: 1 px on standard displays, 2 px on Retina); **One PostScript point** (real-world size: 1 unit = 1/72 inch physically on screen) | **One Apple point** | Display-only scaling at 100% zoom; object dimensions in Geometry are unchanged |

### 4.2 Canvas Fill inspector [STD] (L3540-3544)

- Background fill of the canvas. Same control set as the Fill inspector: "nine fill styles" with their parameters (see 2.1).
- Whether the PRO blend/distortion controls appear here is NOT STATED (not meaningful for a background).

### 4.3 Background Image inspector [STD] (L3546-3551)

Places an image on the canvas background, "similarly to the Image inspector".

| Control | Options | Effect |
|---|---|---|
| Image well / set image | as Image inspector (embed vs link presumably; NOT STATED here) | Sets the background image |
| Sizing (controls above the Mask button) | **Manually Size**, **Stretch**, **Tile** | Sizing mode |
| Grid of four fields | **from left**, **from top**, **sized horizontally**, **sized vertically** | Offset x, offset y, scale x, scale y |
| Opacity slider (beneath the image well) | - | Image opacity |
| Mask button | mentioned as present | Behaviour for a canvas background NOT STATED |

### 4.4 Units inspector [STD] (L3553-3597)

Per-canvas settings ("the type of measurement units you'd like to use for the current canvas").

| Control | Options | Default | Effect |
|---|---|---|---|
| Ruler Units (pop-up) | Full list NOT STATED in this range (it is in an earlier chapter, "Changing Ruler Units to Suit Your Design Needs"). Units named here: **Points (pt)**\*, **Centimeters (cm)**\*, **Inches, fractional (in)**\*, pixels (px), feet (ft); miles, kilometers and meters (m) are used in examples. Asterisked units print to true physical size when Scale is 1:1 | NOT STATED | Display unit for rulers and inspectors. Changing it never changes actual object sizes. Also changeable by Control/right-clicking the canvas or a ruler |
| Scale (pop-up) | Default entry derived from the ruler unit (e.g. ruler in feet gives `12 in = 1 ft`); **Custom** lets the user type either an equation such as `1 cm = 1 m`, `1 in = 12 in`, `1 pt = 1 px`, or a ratio such as `1:2` or `100:93000000` | based on Ruler Units (1:1) | Unit scale: canvas distance to represented distance. With `1 cm = 1 m`, an object 2 cm wide reads as 2 m; the Ruler Units setting changes to the unit on the right of the equation. A ratio respects the chosen Ruler Units (px at 1:2 makes objects "effectively twice as big") |
| Enforce canvas scale (checkbox) | on/off | NOT STATED (described as optional, so off implied) | AMBIGUOUS in the text. What is stated: with it on and scale 1:1, nothing changes. With it on and scale changed (e.g. 1:3), objects and rulers visibly rescale (objects look smaller) while their dimensions as reported in Geometry stay the same. Stencil interaction: at 1:1 stencils are placed at normal size regardless; at 1:4 with Enforce on, a placed stencil is "sized to fit the Canvas Scale" and looks smaller; at 1:4 with Enforce off, a placed stencil both looks and measures four times larger. Reading: Enforce on = keep real-world measurements constant and rescale the drawing; Enforce off = keep drawn size constant and reinterpret measurements |
| Origin (two fields: X, Y) | numbers | 0,0 = upper-left corner of the canvas | Ruler origin. Can also be dragged from the corner where the rulers meet. Geometry X/Y are relative to this origin. Infinite canvas: a base point is the origin and rulers run negative to positive |

### 4.5 Grid inspector [STD] (L3599-3630)

| Control | Type | Default | Effect |
|---|---|---|---|
| Major Grid Spacing | length field | NOT STATED | Size of each major grid square |
| Major grid colour | colour well | NOT STATED | Colour of major lines |
| Minor Grid Steps | integer field | NOT STATED | Number of minor squares across one major square (major 100 px with 10 steps gives 10 px minor squares) |
| Minor grid colour | colour well | NOT STATED | Colour of minor lines |
| Snap to grid | checkbox | NOT STATED | Objects snap to the grid as they are created or moved (does not move existing objects) |
| Show grid lines | checkbox | NOT STATED | Shows the minor grid lines |
| Show major | checkbox (sub-option of Show grid lines) | NOT STATED | Also shows the heavier major grid lines |
| Grid in front | checkbox | NOT STATED | Draws the grid in front of objects |
| Print grid | checkbox | NOT STATED | Includes the grid when printing |
| Align To Grid | button (referred to as "the Align To Grid button below") | - | Snaps the selected, already-placed objects to the grid; same as Arrange > Grid > Align Objects to Grid (Option-Command-[) |

Nudging (arrow keys on a selection) (L3619-3630):
- Snap to grid off: arrow = 1 pt, regardless of ruler units; Shift-arrow = one minor grid step.
- Snap to grid on: arrow = one minor grid step; Shift-arrow = 1 pt.

### 4.6 Diagram Layout and Style inspector [STD] (L3632-3683)

Automatic layout of shapes from the graph formed by connection lines, plus diagram styles.

Layout section:

| Control | Options | Default | Effect |
|---|---|---|---|
| Include (pop-up) | **all objects on the canvas**, or **only objects that are connected to one another** (exact wording NOT STATED) | NOT STATED | Scope of both auto layout and diagram style |
| Layout Type (pop-up) | **Hierarchical**, **Force-directed**, **Circular**, **Radial** | **Hierarchical** | Algorithm; the controls below change with it |
| Direction (buttons; Hierarchical only) | where top-level objects start and which way lower levels are layered. Presumably four directions (top-to-bottom, bottom-to-top, left-to-right, right-to-left); the count and names are NOT STATED | NOT STATED | Growth direction of the hierarchy |
| Rank Separation (field; Hierarchical only) | length | NOT STATED | Distance between one level (rank) and the next |
| Object Separation (field; Hierarchical only) | length | NOT STATED | Distance between objects on the same level |
| Line Length (slider; Force-directed, Circular, Radial) | range NOT STATED | NOT STATED | Target average length of connection lines (lines can stretch and compress) |
| Shape Repulsion (slider; Force-directed, Circular, Radial) | range NOT STATED | NOT STATED | How strongly shapes avoid each other. Small line length plus small repulsion can produce overlaps |
| Auto layout (toggle) | on/off | NOT STATED | Re-run layout whenever connections between objects change |
| (A "lay out now" trigger) | - | - | NOT STATED in this range; only Auto layout is described |

Algorithm descriptions:
- Hierarchical: layers of equally-ranked objects extending in one direction. Honours per-object Rank (3.1).
- Force-directed: grows in semi-random directions from the centre rather than in one direction from an edge. Two sliders: top = line length, bottom = how far apart objects appear.
- Circular: tries to arrange sibling shapes in a circle around their parent.
- Radial: tries to arrange sibling shapes in arcs around their parent.
- Circular and Radial need a parent/child (tree) interpretation of the connection graph, as does the Outline.

Style section:

| Control | Effect |
|---|---|
| **Style:** slot | Shows the currently chosen diagram style |
| **Choose...** (button) | Opens the diagram style chooser; applies a consistent style to all objects in the diagram. The set of available diagram styles and what a style consists of are NOT STATED here (it refers to "the default for that template", so styles are drawn from templates) |
| **Enforce Style** (toggle) | On: the selected style is applied automatically to any new object added to the canvas (objects can still be changed afterwards). Off: new objects keep their original style |
| **Restyle Now** (button) | Re-applies the diagram style to any object that differs from it, discarding user customisations. Holding Option changes it to **Restyle Selection** (selected objects only) |

### 4.7 Canvas Data inspector [PRO] (L3685-3690)

- Edit "the note and other metadata" of a canvas (select the canvas in the sidebar). Described as equivalent to Object Data: a note plus custom data; used for indexing only, no visual effect. Exact fields NOT STATED beyond that (assume name, rich-text note, key/value table).

---

## 5. Document inspectors (tab 4, Command-4)

The chapter intro says these also cover "how the OmniGraffle file is saved" (L2840), but only two panes are described in this range; any file-format/save-options pane is NOT described here.

### 5.1 Margins inspector [STD] (L3696-3700)

| Control | Options | Effect |
|---|---|---|
| Use printer margins (checkbox) | on/off; default NOT STATED | Use the margins from the printer driver (or File > Page Setup custom settings) |
| Custom margins | fields shown only in a screenshot; presumably top, bottom, left, right. Names, units and defaults NOT STATED | User-specified page margins |

Scope is the document (it is in the Document tab).

### 5.2 Document Data inspector [STD] (L3702-3707)

- Fields: **Subject, Copyright, Version, Description, Comments**.
- Pop-up menu for adding list-valued information: **Authors, Organizations, Languages, Keywords, Projects**.
- All exposed to Spotlight. No effect on rendering.

---

## 6. Stencils

### 6.1 Concepts (L3709-3713, L4085-4123)

- A **Stencil** is one reusable object: a single object, or a single group of objects. [STD]
- A **Stencil Set** is a stencil file containing two or more stencils of similar meaning.
- A stencil file is an ordinary OmniGraffle document (same canvas, inspectors, toolbar) flagged as a stencil: extension **`.gstencil`**. May have several canvases.
- Rule: **every top-level object or group on a canvas is one stencil**. Two loose objects plus one group = three stencils. Ungrouped parts of a drawing each become separate stencils, so composite stencils must be grouped.
- Where the Stencil Browser's displayed information comes from:
  - Stencil (set) name: the file name without the extension.
  - Sections: each canvas in the file appears as a collapsible section (disclosure triangle), titled with the canvas name.
  - Individual stencil name: the object's Name (Object Data inspector, PRO); or, without Pro, put each stencil on its own canvas and name the canvas.
  - Dimensions: the object's size, expressed per the file's Units inspector settings.
  - Description: the object's note (Object Data inspector, PRO).
  - Custom data: the object's key/value data (PRO).
- Display order of stencils in the browser = the object order in the stencil file's sidebar (object stacking/outline order); reorder by dragging there. The browser has a "reverse order" view option.
- Tip: set Maintain Aspect Ratio (and optionally scale stroke/font) on stencil objects so users resize them proportionally.
- Enforce canvas scale affects the size at which stencils land on a scaled canvas (see 4.4).

### 6.2 Stencil Browser placement (L3715-3738)

- Default: a fifth tab in the right inspector sidebar. [STD]
- General preferences pop-up "Stencil Browser" chooses one of: **Left Sidebar**, **Right Sidebar**, **Popover** (opened from the toolbar Stencils button), **Floating Window**.
- Open with the toolbar Stencils button or Window > Stencils. No default keyboard shortcut; one can be assigned in the Keyboard Shortcuts window.
- Multiple browsers: double-click a stencil (set) in the Stencil List to open it in its own floating Stencil Browser window; any number may be open. The Action menu's "Open in New Window" does the same. (L3897-3904, L3823)

### 6.3 Stencil Browser layout (L3740-3750)

- Two regions: the **Stencil List** (folders and stencil sets) and the **stencil view** (stencils of the selected set or sets).
- In a sidebar: vertical only; Stencil List on top, stencils below, with a draggable divider bar between them; a button hides/shows the Stencil List.
- In a popover or floating window: side-by-side by default (Stencil List on the left); a control switches the orientation to put the Stencil List on top.

### 6.4 Control bar (L3752-3823)

| Control | Options | Effect |
|---|---|---|
| Stencil Layout (3-segment control) | **Grid View** (stencils as a grid); **List View** (one row per stencil with name and associated metadata); **Canvas View** (stencils shown as they are laid out on the stencil file's canvas) | View type |
| Hide/Show Stencil List (button) | toggle | Hides or shows the Stencil List (top, or left, depending on orientation) |
| Stencil List Location (popover/floating only) | **left side** / **top** | Orientation |
| Stencil View Options (eyeball icon; pop-up depends on the view type) | see below | - |
| Search field | text | Searches stencils on the machine and on Stenciltown |
| Filter (button/field; icon of three stacked lines of decreasing length) | text | Filters stencils within the selected set(s), or refines a search |
| Action menu (gear) | **Edit Stencil** (open the file to edit and save in place); **Edit a Copy** (open a copy as a new untitled stencil file); **Show in Finder**; **Open in New Window** (isolates the selected set in a floating window) | Control-clicking a stencil name in the Stencil List offers Edit Stencil, Edit a Copy and Show in Finder; Control-clicking a folder offers Show in Finder. Whether Open in New Window is also in that contextual menu is NOT STATED |

View options:

| Option | Grid | List | Canvas |
|---|---|---|---|
| Background: **Stencil Canvas** (use the stencil file's canvas background), **White**, **Black** | yes | yes | yes |
| **Reverse Grid Order** / **Reverse List Order** (reverse display order relative to the object hierarchy on the canvas) | yes | yes | no |
| **Show objects on non-printing layers** (e.g. artboard layers) | yes | yes | not listed |
| **Row Height**: **Compact** / **Maximum** | no | yes | no |
| **Visible Metadata** (independent toggles): **Object Name**, **Dimensions**, **Notes**, **Custom Data** (Custom Data is key/value data and "requires OmniGraffle Pro") | no | yes | no |

### 6.5 Search and filter (L3825-3851)

- Search prunes results live as the user types.
- Two result groups: **Search Results** (stencils already on this machine) listed first, then **Stenciltown** (downloadable online results, each with a Download button; only searched when online). A downloaded stencil is saved into the Stencils folder and is then usable like any other.
- Filter then isolates specific stencils within each selected set, e.g. search "Boolean", then filter "Line".
- Filtering matches on names and metadata stored in the stencil set (object names, notes, custom data; exact matched fields NOT STATED).
- Stenciltown is an online community repository; it and File > Submit to Stenciltown are out of scope for a clone (skipped here as instructed).

### 6.6 Using stencils (L3853-3858)

- Add to canvas: select a stencil in the browser and **drag it onto the canvas**. No other insertion gesture (click-to-place, double-click) is described; double-click in the Stencil List opens a new browser window instead.
- The result is a normal, independent, fully editable object (a copy; no link back to the stencil is described).
- `Recents.gstencil` records recently placed stencils (so a "Recents" set exists).

### 6.7 Editing and creating stencils

- **Edit Stencil** (Action menu or Control-click): opens the stencil file as a document; saving overwrites the original in the Stencils folder; the browser updates immediately after save and close. (L3860-3877)
- **Edit a Copy**: contents go into a new Untitled stencil file; save under a different name.
- **Drag objects into a stencil set**: select the set in the Stencil Browser, hold **Option**, and drag the object from the canvas into the stencil view; it is added to that set at once (the stencil file is modified without being opened). (L3879-3895)
- **New stencil from scratch**: File > New Resource > New Stencil. The save sheet opens at the Stencils folder; the Where menu offers the Stencils folder or any subfolder; available in the browser immediately after saving. (L4030-4039)
- **Export an existing document as a stencil**: File > Export (Option-Command-E); choose "OmniGraffle" in the top row; Format = **OmniGraffle Stencil (.gstencil)**; file kind pop-up = **Package File**, **Flat File**, or **Automatic**; checkboxes **Compress on disk**, **Copy linked images into document**, **Make documents read-only**; then save into the Stencils folder. Each object on the canvas becomes an individual stencil. (L4041-4077)
- Stencil view can show objects on non-printing layers (e.g. artboard layers), so by default stencils come only from printing layers (inference from the option's wording).

### 6.8 On-disk locations and organisation rules (L3906-4018)

- Stencils folder (macOS sandbox container):
  - Omni store build: `~/Library/Containers/com.omnigroup.OmniGraffle7/Data/Library/Application Support/The Omni Group/OmniGraffle/Stencils`
  - Mac App Store build: `~/Library/Containers/com.omnigroup.OmniGraffle7.MacAppStore/Data/Library/Application Support/The Omni Group/OmniGraffle/Stencils`
- Contents: a set of pre-curated subfolders (examples named: Colors, "UX and UI"; a stencil set "Solarized Dark"; a "Basic > Shapes" set is referred to at L3588), plus two files:
  - `Recents.gstencil`: remembers recently placed stencils.
  - `stencils.xml`: identifies the `Shapes.gstencil` file inside the app bundle (so the built-in shapes stencil ships in the application bundle, not in the user folder).
  - Moving or deleting those two files does not change behaviour.
- File kinds: `.gstencil`, as a package (directory) or flat file, optionally compressed. The extension must be kept when renaming.
- Organisation rules:
  - Each subfolder of the Stencils folder is shown as a folder in the Stencil List; folders are listed alphabetically.
  - Stencil files loose at the top level of the Stencils folder appear under a virtual **Miscellaneous** folder (no such folder exists on disk).
  - Ordering trick: leading spaces in a folder name sort it first (two spaces before one, etc.); the browser follows plain file-system alphabetical order.
  - Organisation is done in the file manager (rename files, create folders, move files); there is no in-app organiser described.
  - Stenciltown downloads land in the Stencils folder with a 13-digit number in the file name.
  - Stencil display name = file name, so spaces rather than underscores/hyphens are recommended.
  - Nested subfolders (more than one level) are NOT STATED.
  - Templates live in a similar folder structure and can be organised the same way; the default template must not be deleted.
- Show in Finder is available from the Resource Browser (Shift-Command-N; lists stencils in its left sidebar) and from the Stencil Browser's contextual menu.

---

## 7. Workspaces and inspector layout (L2859-2869, L4183-4279)

Only what matters for window layout design.

- A **Workspace** = a saved arrangement of the inspectors. Three built in, switched from the Inspectors menu or function keys: [STD]
  - **Sidebar** (F2): inspectors docked in the main window, right of the canvas. Default. Also Window > Sidebar.
  - **Floating** (F3; Inspectors > Floating): one floating window containing all the tabs of the sidebar.
  - **Palettes** (F4; Inspectors > Palettes): four separate floating palette windows, one per inspector tab (Object, Properties, Canvas, Document), initially stacked over the main window.
- Command-1..4 select the tab, or bring up the corresponding palette window in Palettes mode.
- Purpose: put inspectors on a second display.
- Custom workspaces:
  - **Inspectors > Edit Workspaces** opens a Workspaces window listing workspaces, with a + (Add) button that snapshots the current inspector state (which panes are expanded or collapsed, and which inspectors are in which window) as a new workspace, initially named "Untitled", renameable.
  - Each added workspace is assigned the next function key (F5, F6, ...).
  - Individual inspector panes can be **torn off**: drag a pane by the handle on its right side out of the sidebar; on drop it becomes its own floating window titled "Custom 1". More panes, from any tab, can be dragged into that window. A torn-off pane disappears from the sidebar (a pane lives in exactly one place).
  - A workspace shortcut opens the workspace but does not toggle it closed; the window is closed with its close button. Closing a custom window does not return its panes to the sidebar; switching to the Sidebar workspace (F2) does.
- Design implications: every inspector pane must be an independent, relocatable component with a stable identity; the layout state (pane to container mapping, expansion state, window frames) is application state, not document state.
- Related: the Stencil Browser's own placement (left sidebar, right sidebar, popover, floating window; 6.2) and the Style Tray in the bottom bar (2.11).

---

## 8. Presentation Mode [PRO] (L4281-4340)

The whole chapter is labelled PRO.

### 8.1 Behaviour

- Enter: View > Start Presentation, or Option-Command-P. Exit: Option-Command-P or Escape.
- Takes over the entire screen.
- The **Action Browse tool** is locked in ("sticky"); no other tool can be chosen. Clicking objects triggers their Action inspector actions (including scripts).
- Toolbar and inspectors are inaccessible.
- Left sidebar and menu bar are hidden but appear when the pointer moves to the left or top screen edge; they hide again when the pointer leaves. While presenting, the sidebar lists only canvases and artboards (no layers or objects). Not all menu commands are available (e.g. no rulers, no alignment guides).
- Each canvas is a slide.

### 8.2 Navigation

| Key | Action |
|---|---|
| Up arrow | Previous canvas. When zoomed into an artboard: zoom back out to show the whole canvas |
| Down arrow | Next canvas |
| Left arrow | Select the previous artboard on the current canvas |
| Right arrow | Select the next artboard on the current canvas |
| Left/Right on a canvas with no artboard | Moves backward/forward through canvases to find and select an artboard |
| Left/Right in a document with no artboards | Nothing |
| Option-Command-0 | Zoom to Actual Size |
| Shift-Command-> | Zoom In |
| Shift-Command-< | Zoom Out |

- Selecting an artboard zooms so the objects on that artboard fill the screen.
- AMBIGUOUS: Up is described both as "go back through the canvases" and as "zoom back out to see everything on the canvas" when an artboard is selected. Reading: Up first zooms out if zoomed into an artboard, otherwise goes to the previous canvas.
- Artboards are defined in another chapter; here they are regions on a canvas (on "artboard layers", which are non-printing layers per L3791).

### 8.3 Presentation preferences (OmniGraffle > Preferences > Presentation)

| Preference | Options | Default |
|---|---|---|
| Highlight behaviour | **Highlight objects by pointing** (highlight on mouse-over); **Highlight objects by clicking**; **Don't highlight objects** | NOT STATED |
| Width (slider) | width of the highlight border; range NOT STATED | NOT STATED |
| Show link badge when highlighted (checkbox) | on/off; applies to objects that have an Action: their Action badge is shown (drawn at the object's upper-right corner in the figure) | **on** |
| Highlight colour (colour well, under "Highlight Appearance") | any colour, including a dynamic system colour (selectedControlColor) so that it tracks the OS highlight colour | NOT STATED |

These are application preferences, not document data.

---

## 9. Implied data model

Consolidated list of what must be stored for these inspectors to work. Items editable only in Pro are tagged [PRO], but the model needs them regardless. Types are suggestions; names are mine.

### 9.1 Common to all graphics (shape, line, group)

- Stable identity (targets of Jump-to actions, line endpoints, labels).
- Z-order position within its layer (one shared stacking order for shapes and lines).
- Name (string) [PRO to edit].
- Note (rich text) [PRO to edit]; shown as hover tooltip.
- Custom data: ordered list/map of key to value strings [PRO to edit].
- Action [PRO], one of:
  - None (default)
  - OpenUrl { url_or_path }
  - OpenFile { absolute_path }
  - RunScript { source } (AppleScript in the original)
  - RunAutomationAction { plugin, action } (Omni Automation JavaScript plug-in)
  - JumpTo { HighlightObject { canvas, object } | CenterOnPoint { canvas, point } | ZoomToRect { canvas, rect } | PreviousCanvas | NextCanvas | SpecificCanvas { canvas } }
  - ShowHideLayers { list of (layer, Show | Hide | Toggle) } on the current canvas
- Shadow: mode (None | InFrontOfSameLayerObjects | BehindSameLayerObjects | Inner), blur, colour with alpha, offset (dx, dy).
- Allow connections from lines (bool).
- Layout rank: Default | Minimum | Maximum | SameRank(group id).

### 9.2 Shape

Geometry:
- Bounds: x, y, width, height (stored in canvas points; displayed via origin, unit and scale).
- Rotation (degrees, about the centre).
- Flipped horizontally, flipped vertically (bools).
- Sizing behaviour: maintain aspect ratio (bool), scale stroke (bool), scale font (bool).

Shape:
- Shape kind: a built-in shape name, or a custom path (also the result of Combine/Intersect/Subtract [PRO]; Uncombine implies the operand shapes or separable subpaths are retained).
- Corner radius (0 = sharp).
- Adjustable-shape parameters: arrow/double arrow: arrowhead size parameter; arc/wedge: start angle and end angle; star: point count and inner-radius/pointiness ratio.

Fill:
- Fill type: None | Solid | LinearGradient | RadialGradient | DoubleLinearGradient | DoubleRadialGradient | Stipple | Marker | Squiggle | Plastic.
- Fill colour (RGBA) or pattern (from the pattern palette).
- Gradient colour 2, gradient colour 3 (double gradients).
- Gradient midpoint.
- Gradient angle (linear types).
- Gradient centre point (radial types).
- Blend mode [PRO] (default No Effect; other modes not enumerated in this range).
- Distortion effect [PRO]: None | Blur | Pixelate | Magnify.

Stroke:
- Stroke type: None | Single | Double | Freehand | Plastic | Inner | Outer.
- Colour, thickness.
- Dash pattern (one of 25 presets), join (Miter | Round | Bevel), cap (Butt | Round | Square).
- Plastic stroke: highlight colour, highlight angle, height.

Image (optional):
- Source: embedded data, or link (path/alias) to an external file.
- Opacity.
- Sizing mode: Natural (manual) | Stretch | Tile.
- Offset x, offset y (percentages; natural mode).
- Zoom / scale x and scale y (not in stretch mode).
- Mask: the host shape's geometry acts as the mask; the image has its own offset and scale inside it.
- Derived read-only metadata: kind, pixel size, visible size, DPI, file size, colour space.

Text:
- Rich text content: runs with font family, typeface/face, point size, colour, kerning value, auto-kern flag (default on), leading; horizontal alignment per paragraph (Left | Center | Right | Justify).
- Vertical alignment (Top | Middle | Bottom).
- Text fit mode: FillShape | Overflow | Clip | ResizeShapeToFit | FollowShapePath.
- Wrap to shape (bool).
- [PRO] Use default offsets (bool, default true); custom text box: offset from left, offset from top, width, height.
- [PRO] Text rotation value; rotation mode Relative (default) | Absolute.

Connections:
- Magnets: preset (None | Cardinal N/S/E/W | EachVertex | N-per-side with N from 1 to 10) and/or an explicit list of custom magnet positions (Magnet tool).
- Role as a line label: owning line, position along the line, perpendicular offset, orientation (see Line).

### 9.3 Line

- Line type: Straight | Curved | Orthogonal | Bezier.
- Ordered point list (endpoints plus midpoints); Bezier control points per point.
- Source (tail) attachment and destination (head) attachment: each none, or object id plus optional magnet, or another line.
- Tail arrowhead style and size; head arrowhead style and size (independent). "Reverse" swaps tail and head ends.
- Corner (curve) radius for orthogonal lines.
- Line hop style (at least: none, Round hops over, Round hops under; full list not given in this range).
- Stroke: type, colour, thickness, dash pattern, join, cap (and the plastic parameters).
- Shadow.
- Connection flags: allow connections from lines (line-to-line); allow connections to other objects; allow shapes to become labels; route from object centres.
- Labels: list of label objects (text labels or shapes), each with position along the line (slider value), perpendicular offset (slider value), and orientation: Horizontal | Vertical | Parallel | Perpendicular | Independent | FollowsPath.
- Common fields from 9.1 (name, note, data, action, rank is for objects only as far as stated).

### 9.4 Group (and table)

- Ordered children.
- Connection policy: lines connect to the objects inside the group, or only to the group as a whole.
- Allow connections from lines.
- Common fields from 9.1 (name, note, custom data, action, shadow as applicable).
- A group counts as a single stencil; maintain-aspect/scale flags apply when it is resized.
- Tables are mentioned once alongside groups (L3389) as a group-like object with the same connection option; nothing more is stated in this range.

### 9.5 Canvas

- Name (also the section title in the Stencil Browser).
- Size mode: Fixed | Flexible | Infinite.
- Width, height (Fixed, Flexible).
- Autosize flags: top, bottom, left, right (Flexible).
- Show page breaks (bool); size uses printer pages (bool); print canvas on one page (bool).
- Canvas scroll margin (percent).
- Page orientation: Portrait | Landscape | FromPageSetup (default).
- [PRO] 100% zoom meaning: ScreenPixel | ApplePoint (default) | PostScriptPoint.
- Background fill: the same fill model as a shape (nine types plus none).
- Background image: source, sizing mode (ManuallySize | Stretch | Tile), offset from left, offset from top, horizontal size/scale, vertical size/scale, opacity.
- Units: ruler unit; unit scale (canvas length with unit = represented length with unit, or a pure ratio a:b); enforce canvas scale (bool); ruler origin (x, y).
- Grid: major spacing, minor steps, major colour, minor colour, snap to grid, show grid lines, show major, grid in front, print grid.
- Diagram layout: include scope (all objects | connected objects only); layout type (Hierarchical | ForceDirected | Circular | Radial); hierarchical direction, rank separation, object separation; line length and shape repulsion (non-hierarchical); auto layout (bool).
- Diagram style: chosen style reference; enforce style (bool).
- Canvas data [PRO]: note and metadata (assume rich-text note plus key/value pairs).
- Ordered list of layers.
- Artboards (referenced by Presentation Mode and stencil view options; defined in another chapter).

### 9.6 Layer

Very little about layers is stated in this range; only these requirements follow:

- Identity and name (targets of Show or Hide Layers actions; listed in the sidebar Layers tab; style swatches can be dropped on Layers-tab items).
- Visible flag (toggled at run time by Show/Hide/Toggle actions).
- Prints flag ("non-printing layers") and an artboard-layer kind ("non-printing layers ... such as artboard layers").
- Ordered list of objects forming one shared z-order for shapes and lines (drives line hops and "in front" shadows).
- Everything else about layers (locking, sharing across canvases, etc.) is outside this range.

### 9.7 Document

- Ordered list of canvases (previous/next canvas; slides in Presentation Mode).
- Margins: use printer margins (bool) or custom margins (presumably top, left, bottom, right).
- Document data: subject, copyright, version, description, comments; lists of authors, organizations, languages, keywords, projects.
- Document kind: ordinary document vs stencil (`.gstencil`) vs template.
- File storage options (seen in the export sheet): package vs flat file vs automatic; compress on disk; copy linked images into document; read-only.
- Embedded image store and linked-image references.
- Page setup (paper size, orientation) referenced by Canvas Size and Margins.

### 9.8 Application state (not document data)

- Colour swatch palette (customisable slots with per-slot "restore default").
- Workspaces: the set of saved inspector arrangements, their function-key assignments, pane expansion state, tear-off windows.
- Preferences: hide inspectors that don't apply; Stencil Browser location; align to first object vs to selection; Multi-Touch gestures; presentation highlight mode, width, colour, link badge.
- Stencil library: Stencils folder with subfolders, virtual Miscellaneous folder, Recents set, built-in Shapes set from the application bundle.
- Stencil Browser view state: view type, background, reverse order, row height, visible metadata, show non-printing layers, list orientation.
- Geometry inspector X/Y reference point (most likely UI state).

---

## 10. Gaps in this part of the manual (to resolve from other sources)

These are named or pictured but not specified in lines 2827-4341:

1. The 25 stroke (dash) patterns.
2. The arrowhead (line ending) catalogue for head and tail.
3. The full Line Hops option list.
4. The blending-mode list [PRO].
5. Parameters of Stipple, Marker, Squiggle, Plastic fills and of Freehand and Double strokes.
6. The built-in shape catalogue in the Shape Popover.
7. The pattern palette contents.
8. The full Ruler Units list (covered in an earlier chapter).
9. Hierarchical layout direction options (count and names).
10. Numeric ranges and defaults for nearly every slider and field (blur, thickness, corner radius, kerning, leading, line length, shape repulsion, scroll margin, grid spacing, highlight width).
11. Units of the PRO text offset fields.
12. Custom margin field names in the Margins inspector.
13. Diagram style contents and the list of available styles.
14. Any "document save format" pane that the chapter intro attributes to the Document inspectors.
15. Text margins/padding, "make same size" and a manual "lay out now" command are not mentioned in this range at all.
