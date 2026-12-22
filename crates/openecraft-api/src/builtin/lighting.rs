//! Lighting commands: what the lighting calculation knows of the rooms – their use, the
//! light that use asks for, working plane and reflectances – and of their luminaires
//! with their light distributions, a check of these inputs, the calculation of the
//! light on the working plane and the field of luminaires that gives a room its light
//! ([`openecraft_core::lighting`]); the emergency lighting with its escape routes, open
//! areas and high-risk task areas and a check of what it reaches; the daylight factor of
//! the rooms under an overcast sky with the glass of their windows, and their daylight
//! under the sun and the sky of a moment of the plot.

use super::rooms::room_index;
use super::{add_ctx_commands, info, CtxSpec};
use crate::builtin::common::{int_in, num_in, NO_LIMIT, NO_MAX};
use crate::params::{optional, param, Args, Kind, Param};
use crate::{Ctx, Info, Plugin, Registry};
use openecraft_core::lighting::arrange::{self, Field};
use openecraft_core::lighting::daylight;
use openecraft_core::lighting::emergency::{self, EscapeRoute};
use openecraft_core::lighting::furniture::{self, Obstruction, TaskArea};
use openecraft_core::lighting::glare::{self, Observer};
use openecraft_core::lighting::{self, blind, sky, sun, weather, year, RoomLighting};
use openecraft_core::model::lighting::{Blind, BlindKind, Weather};
use openecraft_core::model::Project;
use openecraft_core::panel;
use openecraft_core::report_queries::Area;
use openecraft_i18n::{tr, tr_const, tr_fmt};
use serde_json::{json, Value};

pub struct Lighting;

/// What the check of the inputs reads.
const READS: &[Area] = &[Area::Layout, Area::Parts];

impl Plugin for Lighting {
    fn info(&self) -> Info {
        info("lighting", tr_const!("Lighting"), tr_const!("Lighting of rooms: their use and the light it asks for, working plane and reflectances, the luminaires with their light distributions"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.check("lighting", tr_const!("Lighting: rooms and luminaires"), |prj, _| Ok(lighting::problems(prj))).check_reads(READS, |rd| Ok(lighting::problems(&rd.view(READS)))).check_trade("installation");
        reg.check("emergency_lighting", tr_const!("Emergency lighting: escape routes, open areas and high-risk task areas"), |prj, _| Ok(emergency::problems(prj))).check_reads(READS, |rd| Ok(emergency::problems(&rd.view(READS)))).check_trade("installation");
        reg.check("daylight", tr_const!("Daylight: rooms that ask for a daylight factor"), |prj, _| Ok(daylight::problems(prj))).check_reads(READS, |rd| Ok(daylight::problems(&rd.view(READS)))).check_trade("installation");
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

const ROOM: &str = tr_const!("Room (location, e.g. +ROOM1)");

/// What a field of luminaires is asked for with.
const FIELD: &[Param] = &[
    param("room", Kind::Str, ROOM),
    param("part", Kind::Str, tr_const!("Part number of a luminaire for the ceiling")),
    optional("required", Kind::Num, tr_const!("Illuminance on the working plane the field is to reach, in lx; without: what the room asks for")),
    optional("keep", Kind::Bool, tr_const!("The luminaires on the ceiling of the room stay and shine with the field; without: the field takes their place")),
];

const NAME: Param = optional("name", Kind::Str, tr_const!("Its name"));
const X: Param = optional("x", Kind::Num, tr_const!("Where its middle goes in the floor plan of the room, mm along x (with z)"));
const Z: Param = optional("z", Kind::Num, tr_const!("Where its middle goes in the floor plan of the room, mm along z (with x)"));
const ANGLE: Param = optional("angle", Kind::Num, tr_const!("Turn about the vertical in degrees, clockwise on the plan"));
const WIDTH: Param = optional("width", Kind::Num, tr_const!("Width in mm"));
const DEPTH: Param = optional("depth", Kind::Num, tr_const!("Depth in mm"));
const HEIGHT: Param = optional("height", Kind::Num, tr_const!("Height in mm"));
const LIFT: Param = optional("lift", Kind::Num, tr_const!("Height of its lower edge above the floor in mm (0: it stands on the floor)"));
const REFLECTANCE: Param = optional("reflectance", Kind::Num, tr_const!("Reflectance of its surfaces, 0 to 1"));
const ABOVE: Param = optional("height", Kind::Num, tr_const!("Height above the floor in mm"));
const TASK_USE: Param = optional("use", Kind::Str, tr_const!("What is done there: a key of list_lighting_uses (office, workshop_fine, …); empty: as the room"));
const TASK_REQUIRED: Param = optional("required", Kind::Num, tr_const!("Required illuminance on the task area in lx; 0: that of its use or of the room"));
const TASK_UNIFORMITY: Param = optional("uniformity", Kind::Num, tr_const!("Required uniformity (smallest over average illuminance), 0 to 1; 0: that of the use"));
const FURNITURE_ID: Param = param("id", Kind::Int, tr_const!("Furniture: its id as list_lighting shows it"));
const TASK_ID: Param = param("id", Kind::Int, tr_const!("Task area: its id as list_lighting shows it"));
const OBSERVER_ID: Param = param("id", Kind::Int, tr_const!("Observer: its id as list_lighting shows it"));
const OBSERVER_X: Param = optional("x", Kind::Num, tr_const!("Where the observer is in the floor plan of the room, mm along x (with z)"));
const OBSERVER_Z: Param = optional("z", Kind::Num, tr_const!("Where the observer is in the floor plan of the room, mm along z (with x)"));
const EYE: Param = optional("eye", Kind::Num, tr_const!("Height of the eyes above the floor in mm: 1200 seated (the default), 1700 standing"));
const VIEW: Param = optional("angle", Kind::Num, tr_const!("Direction of view in degrees, clockwise on the plan: 0 looks along x"));
const TASK_RISK: Param = optional("high_risk", Kind::Bool, tr_const!("Work that is dangerous in the dark is done there: the area keeps a tenth of its illuminance, at least 15 lx, in emergency operation"));
const ROUTE_ID: Param = param("id", Kind::Int, tr_const!("Escape route: its id as calculate_emergency_lighting shows it"));
const ROUTE_WIDTH: Param = optional("width", Kind::Num, tr_const!("Width of the route in mm, 500 to 2000 (default 1000)"));

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_lighting",
        help: tr_const!("Lists what the lighting calculation knows of the rooms: use, required illuminance (lx), uniformity, working plane, reflectances, and the luminaires with their place in the floor plan of the room (x, z in mm), height above the floor, luminous flux (lm), power (W) and where their light distribution comes from (file, flux: only the luminous flux is known, none)"),
        params: &[optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room"))],
        run: |ctx, a| list_lighting(ctx.project(), a),
    },
    CtxSpec {
        name: "calculate_lighting",
        help: tr_const!("Calculates the light of the luminaires in the rooms: the maintained illuminance on the working plane on average, at its darkest and at its brightest point (lx), the uniformity (darkest over average), whether the room reaches what its use asks for, the reflected light in these values on average (lx), the illuminance of ceiling, walls and floor on average (lx), luminous flux (lm) and power (W, W/m²), and the grid of the points (mm). With points: the illuminance at every point, row by row along x, null outside the working plane"),
        params: &[optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room")), optional("points", Kind::Bool, tr_const!("Also give the illuminance at every point of the grid"))],
        run: |ctx, a| calculate_lighting(ctx.project(), a),
    },
    CtxSpec {
        name: "estimate_luminaires",
        help: tr_const!("Finds the smallest regular field of luminaires of a part on the ceiling of a room that reaches the illuminance asked for, by calculating fields of rows and columns: the number of luminaires, the columns, the rows and their spacing (mm), the places in the floor plan of the room (x, z in mm) and what the room gets with them: the maintained illuminance on average and at the darkest point (lx), the uniformity, whether illuminance and uniformity are reached, the share of the luminous flux that is on the working plane and the power (W, W/m²). Luminaires on the walls stay and count. Changes nothing"),
        params: FIELD,
        run: |ctx, a| estimate_luminaires(ctx.project(), a),
    },
    CtxSpec {
        name: "arrange_luminaires",
        help: tr_const!("Puts the smallest regular field of luminaires of a part that reaches the illuminance asked for (see estimate_luminaires) on the ceiling of a room, in place of the luminaires that hang there; gives the field and the items placed"),
        params: FIELD,
        run: arrange_luminaires,
    },
    CtxSpec {
        name: "list_lighting_uses",
        help: tr_const!("Lists the uses a room can have for the lighting calculation, with the illuminance (lx), the uniformity and the limit of the glare rating (UGR) each asks for"),
        params: &[],
        run: |_, _| Ok(uses_json()),
    },
    CtxSpec {
        name: "set_room_lighting",
        help: tr_const!("Sets what the lighting calculation knows of a room: its use or a required illuminance, the working plane, the reflectances of ceiling, walls and floor and the maintenance factor"),
        params: &[
            param("room", Kind::Str, ROOM),
            optional("use", Kind::Str, tr_const!("Use of the room: a key of list_lighting_uses (office, corridor, living, …); empty: none")),
            optional("required", Kind::Num, tr_const!("Required illuminance on the working plane in lx; 0: that of the use")),
            optional("uniformity", Kind::Num, tr_const!("Required uniformity (smallest over average illuminance), 0 to 1; 0: that of the use")),
            optional("ugr_limit", Kind::Num, tr_const!("Largest glare rating (UGR) allowed, 10 to 40; 0: that of the use")),
            optional("plane", Kind::Num, tr_const!("Height of the working plane above the floor in mm (default 750)")),
            optional("wall_zone", Kind::Num, tr_const!("Strip along the walls that is no part of the working plane, in mm (default 500)")),
            optional("ceiling", Kind::Num, tr_const!("Reflectance of the ceiling, 0 to 1 (default 0.7)")),
            optional("walls", Kind::Num, tr_const!("Reflectance of the walls, 0 to 1 (default 0.5)")),
            optional("floor", Kind::Num, tr_const!("Reflectance of the floor, 0 to 1 (default 0.2)")),
            optional("maintenance", Kind::Num, tr_const!("Maintenance factor: the share of the light that is left with aged lamps and dirty surfaces, above 0 up to 1 (default 0.8)")),
            optional("grid", Kind::Num, tr_const!("Distance of the points of the calculation in mm; 0: by the size of the room")),
            optional("open_area", Kind::Bool, tr_const!("People cross the room without a marked route: its floor has to keep 0.5 lx in emergency operation")),
            optional("daylight_factor", Kind::Num, tr_const!("Daylight factor in percent that half of the working plane has to reach under an overcast sky, 0 to 100; 0: that of the use")),
            optional("glass_dirt", Kind::Num, tr_const!("The share of the daylight that dirt leaves on the glass of the windows, above 0 up to 1 (default 0.9)")),
            optional("wall_thickness", Kind::Num, tr_const!("Thickness of the outer walls in mm, 0 to 2000 (default 300): the openings of the windows are as deep")),
            optional("blinds_fixed", Kind::Bool, tr_const!("Over a year the blinds of the room stay as they are set; without: they are lowered so in the hours in which the sun shines on the working plane, and raised in the others")),
            optional("reset", Kind::Bool, tr_const!("Back to the defaults first: no use, no required values")),
        ],
        run: set_room_lighting,
    },
    CtxSpec {
        name: "set_luminaire",
        help: tr_const!("Moves a luminaire on the ceiling of a room on the floor plan, hangs it below the ceiling or turns it: the plane C0 of its light distribution turns with it"),
        params: &[
            param("item", Kind::Int, tr_const!("Luminaire: its item as list_lighting shows it")),
            optional("suspension", Kind::Num, tr_const!("How far it hangs below the ceiling in mm (0: on the ceiling)")),
            optional("turn", Kind::Num, tr_const!("Turn about the vertical in degrees: 0, 90, 180 or 270")),
            X,
            Z,
            optional("emergency", Kind::Num, tr_const!("Luminous flux in lm that an emergency unit of this luminaire gives in emergency operation, whatever its part says; 0: as its part says")),
        ],
        run: set_luminaire,
    },
    CtxSpec {
        name: "add_furniture",
        help: tr_const!("Puts a piece of furniture into a room for the lighting calculation: a box that shades the light and reflects it (desk, shelf, partition, machine), with the size of its kind unless another is given; list_lighting shows the furniture of a room"),
        params: &[param("room", Kind::Str, ROOM), param("kind", Kind::Str, tr_const!("Kind of furniture: desk, shelf, partition or machine")), NAME, X, Z, ANGLE, WIDTH, DEPTH, HEIGHT, LIFT, REFLECTANCE],
        run: add_furniture,
    },
    CtxSpec {
        name: "set_furniture",
        help: tr_const!("Moves, turns or resizes a piece of furniture of a room, lifts it off the floor (a shelf on a wall) or changes its name or its reflectance"),
        params: &[FURNITURE_ID, NAME, X, Z, ANGLE, WIDTH, DEPTH, HEIGHT, LIFT, REFLECTANCE],
        run: set_furniture,
    },
    CtxSpec {
        name: "delete_furniture",
        help: tr_const!("Takes a piece of furniture out of its room"),
        params: &[FURNITURE_ID],
        run: |ctx, a| delete(ctx, a, false),
    },
    CtxSpec {
        name: "add_task_area",
        help: tr_const!("Adds a task area to a room: a rectangle at a height where the light is calculated on its own and has to reach the values of its use, with a band of 500 mm around it that has to reach the next lower step; on a piece of furniture it lies on its top. calculate_lighting gives its values"),
        params: &[param("room", Kind::Str, ROOM), optional("on", Kind::Int, tr_const!("Id of a piece of furniture the task area lies on: it takes its place, its size and its upper edge")), NAME, X, Z, ANGLE, WIDTH, DEPTH, ABOVE, TASK_USE, TASK_REQUIRED, TASK_UNIFORMITY, TASK_RISK],
        run: add_task_area,
    },
    CtxSpec {
        name: "set_task_area",
        help: tr_const!("Moves, turns or resizes a task area of a room, or changes its name, its height, its use or the values it has to reach"),
        params: &[TASK_ID, NAME, X, Z, ANGLE, WIDTH, DEPTH, ABOVE, TASK_USE, TASK_REQUIRED, TASK_UNIFORMITY, TASK_RISK],
        run: set_task_area,
    },
    CtxSpec {
        name: "delete_task_area",
        help: tr_const!("Takes a task area out of its room"),
        params: &[TASK_ID],
        run: |ctx, a| delete(ctx, a, true),
    },
    CtxSpec {
        name: "add_observer",
        help: tr_const!("Puts an observer into a room: someone whose glare from the luminaires is rated (UGR), at a place, with the height of the eyes and a direction of view; a room without observers is rated at assumed seats on a grid that look along both axes of the room"),
        params: &[param("room", Kind::Str, ROOM), NAME, OBSERVER_X, OBSERVER_Z, EYE, VIEW],
        run: add_observer,
    },
    CtxSpec {
        name: "set_observer",
        help: tr_const!("Moves or turns an observer of a room, or changes its name or the height of its eyes"),
        params: &[OBSERVER_ID, NAME, OBSERVER_X, OBSERVER_Z, EYE, VIEW],
        run: set_observer,
    },
    CtxSpec {
        name: "delete_observer",
        help: tr_const!("Takes an observer out of its room"),
        params: &[OBSERVER_ID],
        run: delete_observer,
    },
    CtxSpec {
        name: "add_escape_route",
        help: tr_const!("Adds an escape route to the level of a room for the emergency lighting: its centre line from its start to the exit, through rooms and doors; calculate_emergency_lighting gives its light in emergency operation"),
        params: &[
            param("room", Kind::Str, tr_const!("Room the route begins in (location, e.g. +ROOM1): the route goes on its level")),
            NAME,
            ROUTE_WIDTH,
            optional("points", Kind::Points, tr_const!("The points of its centre line in the floor plan of the room (x, z in mm), from the start to the exit; without: from the middle of the room to its door")),
        ],
        run: add_escape_route,
    },
    CtxSpec {
        name: "set_escape_route",
        help: tr_const!("Changes an escape route: its name, its width, all its points, or one point that is moved, added or taken out"),
        params: &[
            ROUTE_ID,
            NAME,
            ROUTE_WIDTH,
            optional("points", Kind::Points, tr_const!("All points of its centre line in the floor plan of the building (x, z in mm), from the start to the exit")),
            optional("point", Kind::Int, tr_const!("Number of the point that goes to x, z (1: the start)")),
            optional("insert", Kind::Int, tr_const!("Number of the point after which a new point at x, z is added")),
            optional("remove", Kind::Int, tr_const!("Number of the point that is taken out")),
            optional("x", Kind::Num, tr_const!("Where the point goes in the floor plan of the building, mm along x (with z)")),
            optional("z", Kind::Num, tr_const!("Where the point goes in the floor plan of the building, mm along z (with x)")),
        ],
        run: set_escape_route,
    },
    CtxSpec {
        name: "delete_escape_route",
        help: tr_const!("Takes an escape route off its level"),
        params: &[ROUTE_ID],
        run: delete_escape_route,
    },
    CtxSpec {
        name: "calculate_emergency_lighting",
        help: tr_const!("Calculates the emergency lighting: what the luminaires that shine in emergency operation give straight on the floor. For every escape route its points, the illuminance at the darkest and at the brightest point of its centre line and at the darkest point of its middle band (lx), the largest over the smallest, whether it reaches what is asked for and the places – exit, bends, doors – with whether an emergency luminaire hangs within 2 m; for every open area and every room with a high-risk task area the same on its floor and on these areas; and the values asked for. A planning aid with commonly published values, not a verification according to a standard"),
        params: &[],
        run: |ctx, _| Ok(emergency_json(ctx.project())),
    },
    CtxSpec {
        name: "set_glazing",
        help: tr_const!("Sets the glass of a window in a wall or of a roof window for the daylight calculation: the share of the light it lets through and the share of the opening its frame takes; without them the window has what its part says (technical data \"Light transmittance\", \"Frame share\") or 0.7 and 0.3"),
        params: &[
            param("id", Kind::Int, tr_const!("Window: its id as list_lighting shows it")),
            optional("transmittance", Kind::Num, tr_const!("Light transmittance of the glass, above 0 up to 1")),
            optional("frame", Kind::Num, tr_const!("Share of the opening that frame and bars take, 0 to less than 1")),
            optional("reset", Kind::Bool, tr_const!("Back to what the part of the window says first")),
        ],
        run: set_glazing,
    },
    CtxSpec {
        name: "set_blind",
        help: tr_const!("Gives a window in a wall or a roof window – or every window of a room – a blind for the daylight at a moment, or changes the one it has: a fabric with the share of the light it lets through and the share that is openings, or slats with their width, distance, tilt and reflectance, and how far it is lowered. A new blind is all the way down. The part of a window its blind covers lets the sun and the sky through only as the blind does and scatters the rest of what the blind passes into the room; the daylight factor is calculated without blinds"),
        params: &[
            optional("id", Kind::Int, tr_const!("Window: its id as list_lighting shows it")),
            optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1): every window of it that looks to the sky, in place of one window")),
            optional("preset", Kind::Str, tr_const!("A common blind: screen, roller_blind, blackout, venetian_25 or louvres_80")),
            optional("kind", Kind::Str, tr_const!("What it is made of: fabric or slats")),
            optional("lowered", Kind::Num, tr_const!("How far it is lowered from the upper edge of the window, 0 (up) to 1 (all the way down)")),
            optional("transmittance", Kind::Num, tr_const!("Fabric: the share of the light it lets through in all, 0 to 1")),
            optional("openness", Kind::Num, tr_const!("Fabric: the share that is openings, where the light goes straight on, 0 up to the transmittance")),
            optional("width", Kind::Num, tr_const!("Slats: their width in mm")),
            optional("spacing", Kind::Num, tr_const!("Slats: their distance in mm")),
            optional("angle", Kind::Num, tr_const!("Slats: their tilt in degrees, 0 flat to 90 closed with the outer edge down (negative: the outer edge up)")),
            optional("reflectance", Kind::Num, tr_const!("Slats: the share of the light they reflect, 0 to less than 1")),
            optional("remove", Kind::Bool, tr_const!("Take the blind away")),
        ],
        run: set_blind,
    },
    CtxSpec {
        name: "calculate_daylight",
        help: tr_const!("Calculates the daylight factor of a room or of every room: the light on the working plane under an overcast sky in percent of the light outside under the open sky, through the windows in outer walls and the roof windows and reflected by ceiling, walls, floor and furniture, the luminaires off. For every room the average, the median (what half of the working plane reaches), the smallest and the largest value, the daylight factor asked for with the share of the working plane that has it, and its windows; with points the value of every point"),
        params: &[optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room")), optional("points", Kind::Bool, tr_const!("With the daylight factor of every point of the grid"))],
        run: |ctx, a| calculate_daylight(ctx.project(), a),
    },
    CtxSpec {
        name: "set_daylight",
        help: tr_const!("Sets the daylight of the plot for the lighting calculation: the illuminance under the open, overcast sky at which the rooms are calculated with their luminaires and the daylight together, and the illuminance outside that half of the daylight hours of a year reach at the place. With the second, a room whose use asks for daylight asks for the daylight factor that gives 300 lx at it; gives both values and that daylight factor"),
        params: &[
            optional("outside", Kind::Num, tr_const!("Illuminance under the open, overcast sky in lx, above 0 (default 10000)")),
            optional("median", Kind::Num, tr_const!("Illuminance outside that half of the daylight hours of a year reach, in lx; 0: not known")),
            optional("month", Kind::Int, tr_const!("Month of the moment the daylight is shown at, 1 to 12; give it with the day")),
            optional("day", Kind::Int, tr_const!("Day of the month of that moment")),
            optional("time", Kind::Num, tr_const!("Time of that moment on the clocks of the place, hours from midnight (13.5 is 13:30)")),
            optional("zone", Kind::Num, tr_const!("What those clocks are ahead of UTC in hours, summer time counted in (-12 to 14)")),
            optional("zone_of_longitude", Kind::Bool, tr_const!("The clocks run in the time zone of the longitude of the plot again")),
            optional("sky", Kind::Str, tr_const!("Sky of that moment: clear, partly_cloudy or overcast")),
        ],
        run: set_daylight,
    },
    CtxSpec {
        name: "sun_position",
        help: tr_const!("Tells where the sun stands over the plot: its height above the horizon and its direction clockwise from north in degrees, when it rises and sets on that day (hours on the clocks of the place), and the illuminance the sun gives a plane that faces it and the sky a plane under it for the kind of sky (lx). Without a date, a time or a sky it is the moment of the plot (set_daylight); the place is the latitude and the longitude of the reference point of the plot (set_reference_point) unless both are given"),
        params: &[
            optional("month", Kind::Int, tr_const!("Month, 1 to 12; give it with the day")),
            optional("day", Kind::Int, tr_const!("Day of the month")),
            optional("time", Kind::Num, tr_const!("Time on the clocks of the place, hours from midnight (13.5 is 13:30)")),
            optional("latitude", Kind::Num, tr_const!("Latitude in degrees, north positive; give it with the longitude")),
            optional("longitude", Kind::Num, tr_const!("Longitude in degrees, east positive")),
            optional("zone", Kind::Num, tr_const!("What the clocks are ahead of UTC in hours; without: that of the plot, else that of the longitude")),
            optional("sky", Kind::Str, tr_const!("Sky: clear, partly_cloudy or overcast")),
        ],
        run: |ctx, a| sun_position(ctx.project(), a),
    },
    CtxSpec {
        name: "calculate_daylight_at_moment",
        help: tr_const!("Calculates the daylight of a room or of every room at the moment of the plot (set_daylight): the illuminance on the working plane in lx under the sun where it stands then and the sky of that hour, clear, partly cloudy or overcast, through the windows and reflected by the room, the luminaires off. For every room the average, the value half of the working plane reaches, the darkest and the brightest point, how many patches of sunlight lie on its floor and walls and how many hours the sun shines into it on that day, and the glare from the windows at the observers or, without any, at assumed seats: the daylight glare probability (DGP) at the seat with the most and its class, imperceptible, perceptible, disturbing or intolerable. The plot needs the latitude and the longitude of its reference point"),
        params: &[optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room")), optional("points", Kind::Bool, tr_const!("Also give the illuminance at every point of the grid"))],
        run: |ctx, a| calculate_at_moment(ctx.project(), a),
    },
    CtxSpec {
        name: "set_weather",
        help: tr_const!("Gives the plot a year of weather for the daylight of the rooms over a year (calculate_daylight_year): the text of a weather file (EPW) with the radiation of the sun and of the sky in each of the 8760 hours of a year, or, where no file of the place is at hand, a year made up of clear, partly cloudy and overcast days at a latitude and a longitude, which is no weather of any place. The illuminance that half of the daylight hours of the year reach becomes that of the plot (set_daylight). Gives the daylight of the plot with the place of the year, its hours of sunshine and what it sends a plane on the ground"),
        params: &[
            optional("content", Kind::Str, tr_const!("Text of the file")),
            optional("file", Kind::Str, tr_const!("The name of that file")),
            optional("synthetic", Kind::Bool, tr_const!("A year without a file, made up of clear, partly cloudy and overcast days")),
            optional("latitude", Kind::Num, tr_const!("Latitude of the year without a file in degrees, north positive; without: that of the plot (with the longitude)")),
            optional("longitude", Kind::Num, tr_const!("Longitude of the year without a file in degrees, east positive")),
            optional("remove", Kind::Bool, tr_const!("Take the year of weather away")),
        ],
        run: set_weather,
    },
    CtxSpec {
        name: "calculate_daylight_year",
        help: tr_const!("Calculates the daylight of a room or of every room over the year of weather of the plot (set_weather), the luminaires off: the daylight autonomy – the share of the hours of use in which daylight alone gives the illuminance the room asks for – on average over the working plane and the share of the plane where it is at least half, the shares of the hours of use in which the plane is too dark (below 100 lx), lit of use and too bright (above 3000 lx), the hours in which the sun shines on the plane through the bare windows, the hours of use with the blinds lowered, the illuminance on average in the hours of use of each month and the share of the hours of use with disturbing glare from the windows (a daylight glare probability above 0.40) at the observers or at assumed seats. The blinds of a room are lowered as they are set in the hours in which the sun shines on its working plane, or stay so all year (set_room_lighting, blinds_fixed). The hours of use follow the use of the room. A room takes some seconds"),
        params: &[optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room")), optional("points", Kind::Bool, tr_const!("Also give the daylight autonomy and the hours of sun at every point of the grid"))],
        run: |ctx, a| calculate_year(ctx.project(), a),
    },
    CtxSpec {
        name: "calculate_with_daylight",
        help: tr_const!("Calculates the light of the luminaires of a room or of every room together with the daylight under an overcast sky: the illuminance on the working plane (lx) on average, on half of it, at its darkest and at its brightest point, and what the luminaires and the daylight each give on average. The daylight is the daylight factor of each point at the illuminance outside of the plot (set_daylight) or at the one given"),
        params: &[
            optional("room", Kind::Str, tr_const!("Room (location, e.g. +ROOM1); without: every room")),
            optional("outside", Kind::Num, tr_const!("Illuminance under the open, overcast sky in lx; without: that of the plot")),
            optional("points", Kind::Bool, tr_const!("Also give the illuminance at every point of the grid")),
        ],
        run: |ctx, a| calculate_with_daylight(ctx.project(), a),
    },
    CtxSpec {
        name: "set_part_photometry",
        help: tr_const!("Gives a part of the project the light distribution of its manufacturer from the text of an EULUMDAT (.ldt) or IES (.ies) file, or takes it away; the lighting calculation uses it for every luminaire with this part"),
        params: &[
            param("part", Kind::Str, tr_const!("Part number of the luminaire")),
            optional("name", Kind::Str, tr_const!("Name of the file with its extension (.ldt or .ies)")),
            optional("content", Kind::Str, tr_const!("Text of the file")),
            optional("remove", Kind::Bool, tr_const!("Take the light distribution away")),
        ],
        run: set_part_photometry,
    },
];

fn uses_json() -> Value {
    Value::Array(lighting::USES.iter().map(|u| json!({ "use": u.key, "name": tr(u.name), "required": u.lux, "uniformity": u.uniformity, "ugr_limit": (u.ugr > 0.0).then_some(u.ugr), "daylight_factor": (u.daylight > 0.0).then_some(u.daylight) })).collect())
}

fn room_json(prj: &Project, ri: usize) -> Value {
    let e = &prj.layout.enclosures[ri];
    let l = &e.lighting;
    let target = lighting::target(l);
    let lights = lighting::luminaires(prj, ri);
    let list: Vec<Value> = lights
        .iter()
        .map(|x| {
            let mut light = json!({ "item": x.item, "device": x.tag, "part": x.part, "x": x.at[0], "z": x.at[1], "height": x.height, "suspension": x.suspension, "turn": x.turn, "flux": x.flux.round(), "power": x.power, "light": x.source.key() });
            if x.emergency > 0.0 || x.standby {
                light["emergency"] = json!(x.emergency.round());
                light["emergency_luminaire"] = json!(x.standby);
            }
            light
        })
        .collect();
    json!({
        "room": e.name,
        "area": (panel::plot::area(&panel::outline(e)) * 100.0).round() / 100.0,
        "height": e.height,
        "use": l.usage,
        "use_name": lighting::use_of(&l.usage).map(|u| tr(u.name)),
        "required": target.map(|t| t.lux),
        "uniformity": target.map(|t| t.uniformity).filter(|u| *u > 0.0),
        "ugr_limit": Some(lighting::glare_limit(l)).filter(|u| *u > 0.0),
        "plane": l.plane,
        "wall_zone": l.wall_zone,
        "reflectances": { "ceiling": l.ceiling, "walls": l.walls, "floor": l.floor },
        "maintenance": l.maintenance,
        "grid": l.grid,
        "open_area": l.open_area,
        "daylight_factor": Some(daylight::target(&prj.layout.daylight, l)).filter(|d| *d > 0.0),
        "glass_dirt": l.glass_dirt,
        "wall_thickness": l.reveal,
        "blinds_fixed": l.blinds_fixed,
        "hours_of_use": times_json(year::times(&l.usage)),
        "windows": daylight::panes(prj, ri).iter().map(window_json).collect::<Vec<_>>(),
        "luminaires": list,
        "furniture": e.obstructions.iter().map(|o| json!({ "id": o.id, "name": o.name, "x": o.x, "z": o.z, "angle": o.angle, "width": o.width, "depth": o.depth, "height": o.height, "lift": o.lift, "reflectance": o.reflectance })).collect::<Vec<_>>(),
        "task_areas": e.task_areas.iter().enumerate().map(|(i, t)| {
            let target = furniture::task_target(l, t);
            json!({ "id": t.id, "name": furniture::task_name(t, i), "x": t.x, "z": t.z, "angle": t.angle, "width": t.width, "depth": t.depth, "height": t.height, "use": t.usage, "required": target.map(|g| g.lux), "uniformity": target.map(|g| g.uniformity).filter(|u| *u > 0.0), "high_risk": t.high_risk })
        }).collect::<Vec<_>>(),
        "observers": e.observers.iter().enumerate().map(|(i, o)| json!({ "id": o.id, "name": glare::observer_name(o, i), "x": o.x, "z": o.z, "eye": o.eye, "angle": o.angle })).collect::<Vec<_>>(),
        "flux": lights.iter().map(|x| x.flux).sum::<f32>().round(),
        "power": lights.iter().map(|x| x.power).sum::<f32>(),
    })
}

/// A window as the commands answer: where it is, its size and its glass. `sky` says
/// whether daylight comes in through it; one in a wall to another room lets none in.
fn window_json(p: &daylight::Pane) -> Value {
    json!({
        "id": p.id,
        "wall": (p.wall > 0).then_some(p.wall),
        "roof": p.wall == 0,
        "width": p.size[0],
        "height": p.size[1],
        "transmittance": p.transmittance,
        "frame": p.frame,
        "depth": p.depth,
        "sky": p.open,
        "blind": p.blind.as_ref().map(blind_json),
    })
}

/// A blind as the commands answer: what it is made of and how far it is lowered.
fn blind_json(b: &Blind) -> Value {
    let mut out = json!({ "kind": blind::key(b.kind), "lowered": b.lowered });
    match b.kind {
        BlindKind::Fabric => (out["transmittance"], out["openness"]) = (json!(b.transmittance), json!(b.openness)),
        BlindKind::Slats => (out["width"], out["spacing"], out["angle"], out["reflectance"]) = (json!(b.width), json!(b.spacing), json!(b.angle), json!(b.reflectance)),
    }
    out
}

/// The glare of a calculated room: its rating and limit, the seat it comes from and the
/// rating of every observer; why there is none.
fn glare_json(g: &glare::Glare) -> Value {
    let seat = |s: &glare::SeatGlare| {
        json!({
            "id": Some(s.id).filter(|id| *id != 0),
            "name": Some(&s.name).filter(|n| !n.is_empty()),
            "x": rounded(f64::from(s.at[0]) * 1000.0, 0),
            "z": rounded(f64::from(s.at[1]) * 1000.0, 0),
            "eye": rounded(f64::from(s.at[2]) * 1000.0, 0),
            "angle": rounded(f64::from(s.view[1]).atan2(f64::from(s.view[0])).to_degrees().rem_euclid(360.0), 1),
            "ugr": rounded(s.ugr, 1),
            "background": rounded(s.background, 1),
        })
    };
    json!({
        "ugr": g.ugr().map(|u| rounded(u, 1)),
        "limit": Some(g.limit).filter(|l| *l > 0.0),
        "reached": g.meets(),
        "not_rated": g.unrated.map(|u| u.key()),
        "reason": g.unrated.map(|u| tr(u.text())),
        "assumed_seats": g.assumed,
        "seats": g.seats.len(),
        "worst": g.worst().map(seat),
        "observers": if g.assumed { Vec::new() } else { g.seats.iter().map(seat).collect::<Vec<_>>() },
    })
}

/// The glare from the windows of a room at a moment: the daylight glare probability
/// and its class at the seat with the most and at every observer.
fn window_glare_json(g: &lighting::window_glare::WindowGlare) -> Value {
    let seat = |s: &lighting::window_glare::SeatGlare| {
        json!({
            "id": Some(s.id).filter(|id| *id != 0),
            "name": Some(&s.name).filter(|n| !n.is_empty()),
            "x": rounded(f64::from(s.at[0]) * 1000.0, 0),
            "z": rounded(f64::from(s.at[1]) * 1000.0, 0),
            "eye": rounded(f64::from(s.at[2]) * 1000.0, 0),
            "angle": rounded(f64::from(s.view[1]).atan2(f64::from(s.view[0])).to_degrees().rem_euclid(360.0), 1),
            "dgp": rounded(s.dgp, 2),
            "class": s.class().key(),
            "eye_illuminance": rounded(s.eye, 0),
            "sun_seen": s.sun,
        })
    };
    json!({
        "dgp": g.worst().map(|s| rounded(s.dgp, 2)),
        "class": g.worst().map(|s| s.class().key()),
        "assumed_seats": g.assumed,
        "seats": g.seats.len(),
        "worst": g.worst().map(seat),
        "observers": if g.assumed { Vec::new() } else { g.seats.iter().map(seat).collect::<Vec<_>>() },
    })
}

/// The glare from the windows of a room over a year: the share of the hours of use
/// with glare that disturbs at the seat with the most and at every observer, percent.
fn glare_year_json(g: &lighting::window_glare::GlareYear) -> Value {
    let seat = |s: &lighting::window_glare::SeatShare| {
        json!({
            "id": Some(s.id).filter(|id| *id != 0),
            "name": Some(&s.name).filter(|n| !n.is_empty()),
            "x": rounded(f64::from(s.at[0]) * 1000.0, 0),
            "z": rounded(f64::from(s.at[1]) * 1000.0, 0),
            "hours_with_glare": rounded(100.0 * s.share, 1),
        })
    };
    json!({
        "hours_with_glare": g.worst().map(|s| rounded(100.0 * s.share, 1)),
        "assumed_seats": g.assumed,
        "seats": g.seats.len(),
        "worst": g.worst().map(seat),
        "observers": if g.assumed { Vec::new() } else { g.seats.iter().map(seat).collect::<Vec<_>>() },
    })
}

/// The room asked for, or every room of the project.
fn rooms_of(prj: &Project, a: &Args) -> Result<Vec<usize>, String> {
    Ok(match a.str("room").filter(|r| !r.trim().is_empty()) {
        Some(name) => vec![room_index(prj, name)?],
        None => panel::rooms(&prj.layout),
    })
}

fn list_lighting(prj: &Project, a: &Args) -> Result<Value, String> {
    Ok(Value::Array(rooms_of(prj, a)?.into_iter().map(|ri| room_json(prj, ri)).collect()))
}

fn rounded(v: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (v * k).round() / k
}

/// The calculated light of room `ri`; with `points` the value at every point of its grid.
pub fn calculation_json(prj: &Project, ri: usize, points: bool) -> Value {
    let Some(c) = lighting::calculate(prj, ri) else { return Value::Null };
    let e = &prj.layout.enclosures[ri];
    let target = lighting::target(&e.lighting);
    let g = &c.grid;
    let mut out = json!({
        "room": e.name,
        "area": rounded(c.area, 2),
        "luminaires": c.lights,
        "without_light": c.dark,
        "estimated": c.estimated,
        "average": rounded(c.average, 1),
        "minimum": rounded(c.minimum, 1),
        "maximum": rounded(c.maximum, 1),
        "uniformity": rounded(c.uniformity, 2),
        "reflected": rounded(c.reflected, 1),
        "ceiling": rounded(c.surfaces[0], 1),
        "walls": rounded(c.surfaces[1], 1),
        "floor": rounded(c.surfaces[2], 1),
        "required": target.map(|t| rounded(f64::from(t.lux), 1)),
        "required_uniformity": target.map(|t| rounded(f64::from(t.uniformity), 2)).filter(|u| *u > 0.0),
        "reached": target.map(|t| c.meets(&t)),
        "flux": c.flux.round(),
        "power": rounded(c.power, 1),
        "power_density": rounded(c.power_density(), 2),
        "plane": e.lighting.plane,
        "maintenance": e.lighting.maintenance,
        "grid": {
            "x": rounded(g.origin[0] * 1000.0, 1),
            "z": rounded(g.origin[1] * 1000.0, 1),
            "step_x": rounded(g.step[0] * 1000.0, 1),
            "step_z": rounded(g.step[1] * 1000.0, 1),
            "columns": g.nx,
            "rows": g.nz,
            "points": g.points().len(),
        },
    });
    if !c.tasks.is_empty() {
        let task = |t: &lighting::result::TaskResult| {
            json!({
                "id": t.id,
                "name": t.name,
                "average": rounded(t.average, 1),
                "minimum": rounded(t.minimum, 1),
                "maximum": rounded(t.maximum, 1),
                "uniformity": rounded(t.uniformity, 2),
                "around": t.around.map(|a| rounded(a[0], 1)),
                "around_uniformity": t.around.map(|a| rounded(a[1], 2)),
                "required": t.target.map(|g| rounded(f64::from(g.lux), 1)),
                "required_uniformity": t.target.map(|g| rounded(f64::from(g.uniformity), 2)).filter(|u| *u > 0.0),
                "required_around": t.around_target(),
                "reached": t.meets(),
                "points": t.points,
            })
        };
        out["task_areas"] = json!(c.tasks.iter().map(task).collect::<Vec<_>>());
    }
    if let Some(g) = &c.glare {
        out["glare"] = glare_json(g);
    }
    if points {
        let row = |r: usize| (0..g.nx).map(|k| r * g.nx + k).map(|i| g.inside[i].then(|| rounded(f64::from(c.values[i]), 1))).collect::<Vec<_>>();
        out["values"] = json!((0..g.nz).map(row).collect::<Vec<_>>());
    }
    out
}

fn calculate_lighting(prj: &Project, a: &Args) -> Result<Value, String> {
    let points = a.flag("points");
    Ok(Value::Array(rooms_of(prj, a)?.into_iter().map(|ri| calculation_json(prj, ri, points)).collect()))
}

/// The field of luminaires the arguments ask for, with its room.
fn field_of(prj: &Project, a: &Args) -> Result<(usize, Field, bool), String> {
    let ri = room_index(prj, a.req("room"))?;
    let keep = a.flag("keep");
    let field = arrange::field(prj, ri, a.req("part"), num_in(a, "required", 0.0, NO_MAX)?, keep)?;
    Ok((ri, field, keep))
}

fn field_json(prj: &Project, ri: usize, f: &Field) -> Value {
    json!({
        "room": prj.layout.enclosures[ri].name,
        "part": f.part,
        "luminaires": f.places.len(),
        "columns": f.columns,
        "rows": f.rows,
        "spacing_x": rounded(f64::from(f.spacing[0]), 1),
        "spacing_z": rounded(f64::from(f.spacing[1]), 1),
        "places": f.places.iter().map(|q| json!({ "x": rounded(f64::from(q[0]), 1), "z": rounded(f64::from(q[1]), 1) })).collect::<Vec<_>>(),
        "kept": f.kept,
        "required": rounded(f.required, 1),
        "required_uniformity": Some(rounded(f.required_uniformity, 2)).filter(|u| *u > 0.0),
        "average": rounded(f.average, 1),
        "minimum": rounded(f.minimum, 1),
        "uniformity": rounded(f.uniformity, 2),
        "reached": f.reached,
        "flux": f.flux.round(),
        "estimated": f.estimated,
        "utilisation": rounded(f.utilisation, 2),
        "power": rounded(f.power, 1),
        "power_density": rounded(f.power_density, 2),
    })
}

fn estimate_luminaires(prj: &Project, a: &Args) -> Result<Value, String> {
    let (ri, field, _) = field_of(prj, a)?;
    Ok(field_json(prj, ri, &field))
}

fn arrange_luminaires(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let (ri, field, keep) = field_of(prj, a)?;
        let items = arrange::apply(prj, ri, &field, keep)?;
        let mut out = field_json(prj, ri, &field);
        out["items"] = json!(items);
        Ok(out)
    })
}

fn set_room_lighting(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_index(prj, a.req("room"))?;
        let mut l = if a.flag("reset") { RoomLighting::default() } else { prj.layout.enclosures[ri].lighting.clone() };
        if let Some(key) = a.str("use") {
            // The key as the table writes it; an unknown one is refused below.
            l.usage = lighting::use_of(key).map_or_else(|| key.trim().to_string(), |u| u.key.to_string());
        }
        for (name, max, value) in [
            ("required", NO_MAX, &mut l.required),
            ("uniformity", 1.0, &mut l.uniformity),
            ("ugr_limit", 40.0, &mut l.glare),
            ("plane", NO_MAX, &mut l.plane),
            ("wall_zone", NO_MAX, &mut l.wall_zone),
            ("ceiling", 1.0, &mut l.ceiling),
            ("walls", 1.0, &mut l.walls),
            ("floor", 1.0, &mut l.floor),
            ("maintenance", 1.0, &mut l.maintenance),
            ("grid", NO_MAX, &mut l.grid),
        ] {
            if let Some(v) = num_in(a, name, 0.0, max)? {
                *value = v;
            }
        }
        if let Some(open) = truth(a, "open_area") {
            l.open_area = open;
        }
        if let Some(v) = num_in(a, "daylight_factor", 0.0, 100.0)? {
            l.daylight = v;
        }
        if let Some(v) = num_in(a, "glass_dirt", 0.0, 1.0)? {
            l.glass_dirt = v;
        }
        if let Some(v) = num_in(a, "wall_thickness", 0.0, 2000.0)? {
            l.reveal = v;
        }
        if let Some(fixed) = truth(a, "blinds_fixed") {
            l.blinds_fixed = fixed;
        }
        lighting::check_room(&prj.layout.enclosures[ri], &l)?;
        prj.layout.enclosures[ri].lighting = l;
        Ok(room_json(prj, ri))
    })
}

fn set_glazing(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        daylight::set_glazing(prj, id, num_in(a, "transmittance", 0.0, 1.0)?, num_in(a, "frame", 0.0, 1.0)?, a.flag("reset"))?;
        // The window as its room has it now; a roof window lies above a room or none.
        let window = panel::rooms(&prj.layout).into_iter().find_map(|ri| daylight::panes(prj, ri).iter().find(|p| p.id == id).map(|p| (ri, window_json(p))));
        Ok(match window {
            Some((ri, window)) => json!({ "room": prj.layout.enclosures[ri].name, "window": window }),
            None => json!({ "window": id }),
        })
    })
}

fn set_blind(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let room = a.str("room").filter(|r| !r.trim().is_empty());
        let ids: Vec<u64> = match (int_in(a, "id", 1, NO_LIMIT)?, room) {
            (Some(id), None) => vec![id as u64],
            (None, Some(name)) => {
                let ri = room_index(prj, name)?;
                let open: Vec<u64> = daylight::panes(prj, ri).iter().filter(|p| p.open).map(|p| p.id).collect();
                if open.is_empty() {
                    return Err(tr_fmt!("{} has no window to the sky", name));
                }
                open
            }
            _ => return Err(tr("Give the window (id) or the room").to_string()),
        };
        let kind = a.str("kind").map(|key| blind::from_key(key).ok_or_else(|| tr_fmt!("No kind of blind is \"{}\": fabric or slats", key))).transpose()?;
        let change = blind::Change {
            kind,
            lowered: num_in(a, "lowered", 0.0, 1.0)?,
            transmittance: num_in(a, "transmittance", 0.0, 1.0)?,
            openness: num_in(a, "openness", 0.0, 1.0)?,
            width: num_in(a, "width", 0.0, 500.0)?,
            spacing: num_in(a, "spacing", 0.0, 500.0)?,
            angle: num_in(a, "angle", -90.0, 90.0)?,
            reflectance: num_in(a, "reflectance", 0.0, 1.0)?,
        };
        for &id in &ids {
            if a.flag("remove") {
                blind::remove(prj, id)?;
            } else {
                blind::set(prj, id, a.str("preset"), &change)?;
            }
        }
        // The windows as their rooms have them now; a roof window lies above a room or none.
        let windows: Vec<Value> = panel::rooms(&prj.layout)
            .into_iter()
            .flat_map(|ri| daylight::panes(prj, ri).into_iter().filter(|p| ids.contains(&p.id)).map(move |p| (ri, p)).collect::<Vec<_>>())
            .map(|(ri, p)| json!({ "room": prj.layout.enclosures[ri].name, "window": window_json(&p) }))
            .collect();
        Ok(match (room, windows.len()) {
            (None, 1) => windows.into_iter().next().unwrap_or_default(),
            (None, _) => json!({ "window": ids[0] }),
            _ => Value::Array(windows),
        })
    })
}

/// The daylight of room `ri`: its daylight factors, what is asked for and its windows.
pub fn daylight_json(prj: &Project, ri: usize, points: bool) -> Value {
    let e = &prj.layout.enclosures[ri];
    let Some(c) = daylight::calculate(prj, ri) else { return json!({ "room": e.name }) };
    let percent = |v: f64| rounded(v, 2);
    let day = &prj.layout.daylight;
    let asked = daylight::target(day, &e.lighting);
    // Where the daylight factor asked for comes from: typed for the room, the place or the use.
    let from = if asked <= 0.0 {
        None
    } else if e.lighting.daylight > 0.0 {
        Some("room")
    } else if daylight::of_place(day).is_some() {
        Some("place")
    } else {
        Some("use")
    };
    let shaded = lighting::scene::daylight(prj, ri).is_some_and(|s| !lighting::outside::Outside::new(&s, daylight::Sky::Overcast).free());
    let mut out = json!({
        "room": e.name,
        "sky": "overcast",
        "unit": "%",
        "required_by": from,
        "median_outside": Some(day.median).filter(|m| *m > 0.0),
        "shaded": shaded,
        "average": percent(c.average),
        "median": percent(c.median),
        "minimum": percent(c.minimum),
        "maximum": percent(c.maximum),
        "uniformity": rounded(c.uniformity, 2),
        "reflected": percent(c.reflected),
        "required": Some(asked).filter(|d| *d > 0.0),
        "share": (asked > 0.0).then(|| rounded(daylight::share_above(&c, f64::from(asked)), 2)),
        "reached": (asked > 0.0).then(|| daylight::meets(&c, asked)),
        "glass_dirt": e.lighting.glass_dirt,
        "windows": daylight::panes(prj, ri).iter().map(window_json).collect::<Vec<_>>(),
        "plane": e.lighting.plane,
        "grid": {
            "x": rounded(c.grid.origin[0] * 1000.0, 1),
            "z": rounded(c.grid.origin[1] * 1000.0, 1),
            "step_x": rounded(c.grid.step[0] * 1000.0, 1),
            "step_z": rounded(c.grid.step[1] * 1000.0, 1),
            "columns": c.grid.nx,
            "rows": c.grid.nz,
            "points": c.grid.points().len(),
        },
    });
    if points {
        out["values"] = Value::Array(c.grid.points().into_iter().map(|i| { let q = c.grid.point(i); json!({ "x": (q[0] * 1000.0).round(), "z": (q[1] * 1000.0).round(), "daylight_factor": percent(f64::from(c.values[i])) }) }).collect());
    }
    out
}

fn calculate_daylight(prj: &Project, a: &Args) -> Result<Value, String> {
    Ok(Value::Array(rooms_of(prj, a)?.into_iter().map(|ri| daylight_json(prj, ri, a.flag("points"))).collect()))
}

/// Where the sun stands over `place` on day `day` of the year at `hour` and what it and
/// a sky of `weather` give then.
fn sun_json(place: &sun::Place, day: u32, hour: f64, weather: Weather) -> Value {
    let at = sun::position(place, day, hour);
    let up = at.altitude.to_radians().sin();
    let times = sun::rise_and_set(place, day);
    json!({
        "latitude": place.latitude,
        "longitude": place.longitude,
        "zone": place.zone,
        "day_of_year": day,
        "time": rounded(hour, 3),
        "altitude": rounded(at.altitude, 2),
        "azimuth": rounded(at.azimuth, 2),
        "sunrise": times.map(|t| rounded(t[0], 2)),
        "sunset": times.map(|t| rounded(t[1], 2)),
        "sky": sky::key(weather),
        "direct_normal": rounded(sky::beam(weather, day, up), 0),
        "diffuse_horizontal": rounded(sky::diffuse(weather, up), 0),
    })
}

/// The daylight of the plot as the commands answer.
fn plot_daylight_json(prj: &Project) -> Value {
    let day = &prj.layout.daylight;
    let m = &day.moment;
    let sun = sun::place(prj).zip(sun::checked(m).ok()).map(|(place, of_year)| sun_json(&place, of_year, f64::from(m.hour), m.sky));
    json!({
        "outside": day.outside,
        "median": Some(day.median).filter(|m| *m > 0.0),
        "level": daylight::LEVEL,
        "daylight_factor": daylight::of_place(day).map(|d| rounded(f64::from(d), 2)),
        "moment": { "month": m.month, "day": m.day, "time": rounded(f64::from(m.hour), 3), "zone": m.zone, "sky": sky::key(m.sky), "sun": sun },
        "weather": prj.layout.weather.as_ref().map(weather_json),
    })
}

/// A year of weather as the commands answer: its place and what it comes to.
fn weather_json(w: &openecraft_core::model::lighting::WeatherYear) -> Value {
    let sum = weather::summary(w);
    json!({
        "place": w.place,
        "file": Some(&w.hours.name).filter(|n| !n.is_empty()),
        "synthetic": w.hours.name.is_empty(),
        "latitude": w.latitude,
        "longitude": w.longitude,
        "zone": w.zone,
        "hours_of_sunshine": sum.map(|s| s.sunshine),
        "global_horizontal": sum.map(|s| rounded(s.global, 0)),
        "median": sum.map(|s| s.median.round()),
    })
}

fn times_json(t: year::Times) -> Value {
    json!({ "from": t.from, "to": t.to, "days_a_week": t.days, "hours": t.hours() })
}

fn set_weather(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let year = if a.flag("remove") {
            None
        } else if let Some(text) = a.str("content") {
            Some(weather::read_epw(a.str("file").unwrap_or("weather.epw"), text)?)
        } else if a.flag("synthetic") {
            let at = match (num_in(a, "latitude", -90.0, 90.0)?, num_in(a, "longitude", -180.0, 180.0)?) {
                (Some(latitude), Some(longitude)) => [latitude, longitude],
                (None, None) => sun::place(prj).map(|p| [p.latitude as f32, p.longitude as f32]).ok_or_else(|| tr("Give the latitude and the longitude: the reference point of the plot has none").to_string())?,
                _ => return Err(tr("Give the latitude and the longitude together").to_string()),
            };
            Some(weather::synthetic("", at[0], at[1]))
        } else {
            return Err(tr("Give the text of a weather file (epw), synthetic or remove").to_string());
        };
        weather::set_weather(prj, year)?;
        Ok(plot_daylight_json(prj))
    })
}

/// The daylight of room `ri` over the year `y`.
pub fn year_json(prj: &Project, ri: usize, y: &year::Year, points: bool) -> Value {
    let e = &prj.layout.enclosures[ri];
    let percent = |share: f64| rounded(100.0 * share, 1);
    let [autonomy, sun] = &y.maps;
    let mut out = json!({
        "room": e.name,
        "required": y.target,
        "hours_of_use": times_json(y.times),
        "daylight_autonomy": rounded(y.autonomy, 1),
        "plane_with_half": percent(y.half),
        "too_dark": percent(y.bands[0]),
        "useful": percent(y.bands[1]),
        "too_bright": percent(y.bands[2]),
        "hours_of_sun": rounded(y.sun[0], 0),
        "most_hours_of_sun": rounded(y.sun[1], 0),
        "blinds": y.lowered.map(|hours| json!({ "rule": if e.lighting.blinds_fixed { "fixed" } else { "sun" }, "hours_lowered": hours })),
        "months": y.months().map(|lux| rounded(lux, 0)),
        "points": autonomy.grid.points().len(),
        "glare": glare_year_json(&y.glare),
    });
    if points {
        out["values"] = Value::Array(
            autonomy
                .grid
                .points()
                .into_iter()
                .map(|i| {
                    let q = autonomy.grid.point(i);
                    json!({ "x": (q[0] * 1000.0).round(), "z": (q[1] * 1000.0).round(), "autonomy": rounded(f64::from(autonomy.values[i]), 1), "hours_of_sun": sun.values[i] })
                })
                .collect(),
        );
    }
    out
}

fn calculate_year(prj: &Project, a: &Args) -> Result<Value, String> {
    if prj.layout.weather.is_none() {
        return Err(tr("The plot has no year of weather (set_weather)").to_string());
    }
    let rooms = rooms_of(prj, a)?;
    Ok(Value::Array(rooms.into_iter().map(|ri| year::calculate(prj, ri).map_or_else(|| json!({ "room": prj.layout.enclosures[ri].name }), |y| year_json(prj, ri, &y, a.flag("points")))).collect()))
}

/// The month and the day of the arguments; they come together.
fn date_of(a: &Args) -> Result<Option<[u8; 2]>, String> {
    match (int_in(a, "month", 1, 12)?, int_in(a, "day", 1, 31)?) {
        (Some(month), Some(day)) => Ok(Some([month as u8, day as u8])),
        (None, None) => Ok(None),
        _ => Err(tr("Give the month and the day together").to_string()),
    }
}

fn sky_of(a: &Args) -> Result<Option<Weather>, String> {
    a.str("sky").map(|key| sky::from_key(key).ok_or_else(|| tr_fmt!("No sky is \"{}\": clear, partly_cloudy or overcast", key))).transpose()
}

fn set_daylight(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        daylight::set_daylight(prj, num_in(a, "outside", 0.0, NO_MAX)?, num_in(a, "median", 0.0, NO_MAX)?)?;
        let zone = match num_in(a, "zone", -12.0, 14.0)? {
            Some(zone) => Some(Some(zone)),
            None => a.flag("zone_of_longitude").then_some(None),
        };
        sun::set_moment(prj, date_of(a)?, num_in(a, "time", 0.0, 24.0)?, zone, sky_of(a)?)?;
        Ok(plot_daylight_json(prj))
    })
}

fn sun_position(prj: &Project, a: &Args) -> Result<Value, String> {
    let m = &prj.layout.daylight.moment;
    let [month, day] = date_of(a)?.unwrap_or([m.month, m.day]);
    let of_year = sun::day_of_year(month, day).ok_or_else(|| tr("The month is 1 to 12 and the day one of that month").to_string())?;
    let typed = match (num_in(a, "latitude", -90.0, 90.0)?, num_in(a, "longitude", -180.0, 180.0)?) {
        (Some(latitude), Some(longitude)) => Some((f64::from(latitude), f64::from(longitude))),
        (None, None) => None,
        _ => return Err(tr("Give the latitude and the longitude together").to_string()),
    };
    let zone = num_in(a, "zone", -12.0, 14.0)?.map(f64::from);
    let place = match (typed, sun::place(prj)) {
        (Some((latitude, longitude)), _) => sun::Place { latitude, longitude, zone: zone.unwrap_or_else(|| sun::zone_of(longitude)) },
        (None, Some(of_plot)) => sun::Place { zone: zone.unwrap_or(of_plot.zone), ..of_plot },
        (None, None) => return Err(tr("The reference point of the plot has no latitude and longitude: give both").to_string()),
    };
    let hour = num_in(a, "time", 0.0, 24.0)?.unwrap_or(m.hour);
    Ok(sun_json(&place, of_year, f64::from(hour), sky_of(a)?.unwrap_or(m.sky)))
}

/// The daylight of room `ri` at the moment of the plot, lx.
pub fn at_moment_json(prj: &Project, ri: usize, points: bool) -> Value {
    let e = &prj.layout.enclosures[ri];
    let m = &prj.layout.daylight.moment;
    let Some((c, over)) = daylight::calculate_at_moment(prj, ri).zip(lighting::scene::sky_of_moment(prj, ri)) else { return json!({ "room": e.name }) };
    let mut out = json!({
        "room": e.name,
        "sky": sky::key(m.sky),
        "unit": "lx",
        "sun_up": over.sun[2] > 0.0,
        "direct_normal": rounded(over.beam, 0),
        "diffuse_horizontal": rounded(over.diffuse, 0),
        "average": rounded(c.average, 1),
        "median": rounded(c.median, 1),
        "minimum": rounded(c.minimum, 1),
        "maximum": rounded(c.maximum, 1),
        "uniformity": rounded(c.uniformity, 2),
        "reflected": rounded(c.reflected, 1),
        "sunlit_patches": c.sunlit.len(),
        "hours_of_sun": sun::hours(prj, ri, m.month, m.day).map(|h| rounded(h, 2)),
        "windows": daylight::panes(prj, ri).iter().filter(|p| p.open).count(),
        "blinds": c.blinds.len(),
        "points": c.grid.points().len(),
    });
    if let Some(g) = &c.window_glare {
        out["glare"] = window_glare_json(g);
    }
    if points {
        out["values"] = Value::Array(c.grid.points().into_iter().map(|i| { let q = c.grid.point(i); json!({ "x": (q[0] * 1000.0).round(), "z": (q[1] * 1000.0).round(), "lux": rounded(f64::from(c.values[i]), 1) }) }).collect());
    }
    out
}

fn calculate_at_moment(prj: &Project, a: &Args) -> Result<Value, String> {
    if sun::place(prj).is_none() {
        return Err(tr("The reference point of the plot has no latitude and longitude: the sun cannot be placed").to_string());
    }
    Ok(Value::Array(rooms_of(prj, a)?.into_iter().map(|ri| at_moment_json(prj, ri, a.flag("points"))).collect()))
}

/// The luminaires of room `ri` and its daylight together at `outside` lx under the open sky.
pub fn with_daylight_json(prj: &Project, ri: usize, outside: f64, points: bool) -> Value {
    let e = &prj.layout.enclosures[ri];
    let both = lighting::calculate(prj, ri).zip(daylight::calculate(prj, ri)).and_then(|(night, day)| Some((lighting::result::with_daylight(&night, &day, outside)?, night, day)));
    let Some((c, night, day)) = both else { return json!({ "room": e.name }) };
    let target = lighting::target(&e.lighting);
    let mut out = json!({
        "room": e.name,
        "sky": "overcast",
        "outside": rounded(outside, 0),
        "unit": "lx",
        "average": rounded(c.average, 1),
        "median": rounded(c.median, 1),
        "minimum": rounded(c.minimum, 1),
        "maximum": rounded(c.maximum, 1),
        "uniformity": rounded(c.uniformity, 2),
        "luminaires": rounded(night.average, 1),
        "daylight": rounded(day.average * outside / 100.0, 1),
        "daylight_factor": rounded(day.average, 2),
        "required": target.map(|t| t.lux),
        "reached": target.map(|t| c.meets(&t)),
        "points": c.grid.points().len(),
    });
    if points {
        out["values"] = Value::Array(c.grid.points().into_iter().map(|i| { let q = c.grid.point(i); json!({ "x": (q[0] * 1000.0).round(), "z": (q[1] * 1000.0).round(), "lux": rounded(f64::from(c.values[i]), 1) }) }).collect());
    }
    out
}

fn calculate_with_daylight(prj: &Project, a: &Args) -> Result<Value, String> {
    let outside = match num_in(a, "outside", 0.0, NO_MAX)? {
        Some(lux) => f64::from(lux),
        None => f64::from(prj.layout.daylight.outside),
    };
    Ok(Value::Array(rooms_of(prj, a)?.into_iter().map(|ri| with_daylight_json(prj, ri, outside, a.flag("points"))).collect()))
}

fn set_luminaire(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let item = int_in(a, "item", 1, NO_LIMIT)?.unwrap_or(0) as u64;
        let ri = lighting::room_of_luminaire(prj, item).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No luminaire is item {}", item)))?;
        if let Some(drop) = num_in(a, "suspension", 0.0, NO_MAX)? {
            lighting::set_suspension(prj, ri, item, drop)?;
        }
        if let Some(degrees) = a.num("turn") {
            lighting::set_turn(prj, ri, item, degrees)?;
        }
        match (a.num("x"), a.num("z")) {
            (Some(x), Some(z)) => lighting::move_to(prj, ri, item, [x, z])?,
            (None, None) => {}
            _ => return Err(tr("Give x and z together").to_string()),
        }
        if let Some(flux) = num_in(a, "emergency", 0.0, NO_MAX)? {
            emergency::set_unit(prj, ri, item, flux)?;
        }
        Ok(room_json(prj, ri))
    })
}

/// A yes or no the arguments give; `None`: not said.
fn truth(a: &Args, name: &str) -> Option<bool> {
    a.0.get(name).and_then(Value::as_bool)
}

/// Place and turn as the arguments give them: x and z together.
fn place(a: &Args, x: &mut f32, z: &mut f32, angle: &mut f32) -> Result<(), String> {
    match (a.num("x"), a.num("z")) {
        (Some(nx), Some(nz)) => (*x, *z) = (nx, nz),
        (None, None) => {}
        _ => return Err(tr("Give x and z together").to_string()),
    }
    if let Some(v) = a.num("angle").filter(|v| v.is_finite()) {
        *angle = v.rem_euclid(360.0);
    }
    Ok(())
}

/// A piece of furniture with the values of the arguments.
fn furniture_values(a: &Args, mut o: Obstruction) -> Result<Obstruction, String> {
    if let Some(name) = a.str("name") {
        o.name = name.trim().to_string();
    }
    place(a, &mut o.x, &mut o.z, &mut o.angle)?;
    for (name, max, value) in [("width", NO_MAX, &mut o.width), ("depth", NO_MAX, &mut o.depth), ("height", NO_MAX, &mut o.height), ("lift", NO_MAX, &mut o.lift), ("reflectance", 1.0, &mut o.reflectance)] {
        if let Some(v) = num_in(a, name, 0.0, max)? {
            *value = v;
        }
    }
    Ok(o)
}

/// A task area with the values of the arguments.
fn task_values(a: &Args, mut t: TaskArea) -> Result<TaskArea, String> {
    if let Some(name) = a.str("name") {
        t.name = name.trim().to_string();
    }
    place(a, &mut t.x, &mut t.z, &mut t.angle)?;
    if let Some(key) = a.str("use") {
        t.usage = lighting::use_of(key).map_or_else(|| key.trim().to_string(), |u| u.key.to_string());
    }
    for (name, max, value) in [("width", NO_MAX, &mut t.width), ("depth", NO_MAX, &mut t.depth), ("height", NO_MAX, &mut t.height), ("required", NO_MAX, &mut t.required), ("uniformity", 1.0, &mut t.uniformity)] {
        if let Some(v) = num_in(a, name, 0.0, max)? {
            *value = v;
        }
    }
    if let Some(risk) = truth(a, "high_risk") {
        t.high_risk = risk;
    }
    Ok(t)
}

fn id_of(a: &Args) -> Result<u64, String> {
    Ok(int_in(a, "id", 1, NO_LIMIT)?.unwrap_or(0) as u64)
}

fn add_furniture(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_index(prj, a.req("room"))?;
        let id = furniture::add_obstruction(prj, ri, a.req("kind"), None)?;
        let new = prj.layout.enclosures[ri].obstructions.iter().find(|o| o.id == id).cloned().unwrap_or_default();
        // Nothing stays of a piece whose values are refused.
        let set = furniture_values(a, new).and_then(|o| furniture::set_obstruction(prj, ri, id, |slot| *slot = o));
        if let Err(e) = set {
            let _ = furniture::remove(prj, ri, id);
            return Err(e);
        }
        Ok(json!({ "id": id, "room": room_json(prj, ri) }))
    })
}

fn set_furniture(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let found = furniture::room_of(prj, id).and_then(|ri| prj.layout.enclosures[ri].obstructions.iter().find(|o| o.id == id).cloned().map(|o| (ri, o)));
        let (ri, o) = found.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No furniture {}", id)))?;
        let o = furniture_values(a, o)?;
        furniture::set_obstruction(prj, ri, id, |slot| *slot = o)?;
        Ok(room_json(prj, ri))
    })
}

fn add_task_area(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_index(prj, a.req("room"))?;
        let on = int_in(a, "on", 1, NO_LIMIT)?.map(|v| v as u64);
        let id = furniture::add_task_area(prj, ri, None, on)?;
        let new = prj.layout.enclosures[ri].task_areas.iter().find(|t| t.id == id).cloned().unwrap_or_default();
        let set = task_values(a, new).and_then(|t| furniture::set_task_area(prj, ri, id, |slot| *slot = t));
        if let Err(e) = set {
            let _ = furniture::remove(prj, ri, id);
            return Err(e);
        }
        Ok(json!({ "id": id, "room": room_json(prj, ri) }))
    })
}

fn set_task_area(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let found = furniture::room_of(prj, id).and_then(|ri| prj.layout.enclosures[ri].task_areas.iter().find(|t| t.id == id).cloned().map(|t| (ri, t)));
        let (ri, t) = found.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No task area {}", id)))?;
        let t = task_values(a, t)?;
        furniture::set_task_area(prj, ri, id, |slot| *slot = t)?;
        Ok(room_json(prj, ri))
    })
}

/// Takes a piece of furniture (`task` false) or a task area out of its room.
fn delete(ctx: &mut Ctx, a: &Args, task: bool) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let missing = || if task { crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No task area {}", id)) } else { crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No furniture {}", id)) };
        let ri = furniture::room_of(prj, id).ok_or_else(missing)?;
        let e = &prj.layout.enclosures[ri];
        if task != e.task_areas.iter().any(|t| t.id == id) {
            return Err(missing());
        }
        furniture::remove(prj, ri, id)?;
        Ok(room_json(prj, ri))
    })
}

/// An observer with the values of the arguments.
fn observer_values(a: &Args, mut o: Observer) -> Result<Observer, String> {
    if let Some(name) = a.str("name") {
        o.name = name.trim().to_string();
    }
    place(a, &mut o.x, &mut o.z, &mut o.angle)?;
    if let Some(v) = num_in(a, "eye", 0.0, NO_MAX)? {
        o.eye = v;
    }
    Ok(o)
}

fn add_observer(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_index(prj, a.req("room"))?;
        let id = glare::add_observer(prj, ri, None)?;
        let new = prj.layout.enclosures[ri].observers.iter().find(|o| o.id == id).cloned().unwrap_or_default();
        // Nothing stays of an observer whose values are refused.
        let set = observer_values(a, new).and_then(|o| glare::set_observer(prj, ri, id, |slot| *slot = o));
        if let Err(e) = set {
            let _ = glare::remove_observer(prj, ri, id);
            return Err(e);
        }
        Ok(json!({ "id": id, "room": room_json(prj, ri) }))
    })
}

fn set_observer(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let found = glare::room_of_observer(prj, id).and_then(|ri| prj.layout.enclosures[ri].observers.iter().find(|o| o.id == id).cloned().map(|o| (ri, o)));
        let (ri, o) = found.ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No observer {}", id)))?;
        let o = observer_values(a, o)?;
        glare::set_observer(prj, ri, id, |slot| *slot = o)?;
        Ok(room_json(prj, ri))
    })
}

fn delete_observer(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let ri = glare::room_of_observer(prj, id).ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No observer {}", id)))?;
        glare::remove_observer(prj, ri, id)?;
        Ok(room_json(prj, ri))
    })
}

/// An escape route as the commands answer: where it is and its points.
fn route_json(prj: &Project, id: u64) -> Value {
    let Some((bi, li, i)) = emergency::find_route(prj, id) else { return Value::Null };
    let b = &prj.layout.buildings[bi];
    let r = &b.levels[li].escape_routes[i];
    json!({
        "id": r.id,
        "name": emergency::route_name(r, i),
        "building": b.name,
        "level": b.levels[li].name,
        "width": r.width,
        "length": rounded(f64::from(emergency::length(r)) / 1000.0, 2),
        "points": r.points.iter().map(|q| json!([rounded(f64::from(q[0]), 1), rounded(f64::from(q[1]), 1)])).collect::<Vec<_>>(),
    })
}

/// The emergency lighting of the project: what is asked for, the escape routes and the
/// rooms that are open areas or have high-risk task areas, each with its light.
pub fn emergency_json(prj: &Project) -> Value {
    let lux = |v: f64| rounded(v, 2);
    let routes: Vec<Value> = emergency::routes(prj)
        .iter()
        .map(|r| {
            let mut out = route_json(prj, r.id);
            out["rooms"] = json!(r.rooms.iter().map(|&ri| prj.layout.enclosures[ri].name.clone()).collect::<Vec<_>>());
            out["minimum"] = json!(lux(r.minimum));
            out["maximum"] = json!(lux(r.maximum));
            out["band_minimum"] = json!(lux(r.band));
            out["ratio"] = json!(r.ratio().map(|v| rounded(v, 1)));
            out["reached"] = json!(r.meets());
            out["darkest"] = json!(r.darkest.map(|q| json!([rounded(f64::from(q[0]), 0), rounded(f64::from(q[1]), 0)])));
            out["not_calculated"] = json!(rounded(r.gap, 2));
            out["places"] = json!(r.places.iter().map(|p| json!({ "kind": p.kind.key(), "x": rounded(f64::from(p.at[0]), 0), "z": rounded(f64::from(p.at[1]), 0), "luminaire": p.lit })).collect::<Vec<_>>());
            out
        })
        .collect();
    let rooms: Vec<Value> = emergency::rooms(prj)
        .into_iter()
        .filter_map(|ri| {
            let (e, c) = (&prj.layout.enclosures[ri], emergency::calculate(prj, ri)?);
            let tasks: Vec<Value> = c
                .tasks
                .iter()
                .map(|t| json!({ "id": t.id, "name": t.name, "average": lux(t.average), "minimum": lux(t.minimum), "uniformity": rounded(t.uniformity, 2), "required": t.target.map(|g| g.lux), "required_uniformity": t.target.map(|g| rounded(f64::from(g.uniformity), 2)), "reached": t.meets() }))
                .collect();
            Some(json!({
                "room": e.name,
                "open_area": e.lighting.open_area,
                "luminaires": c.lights,
                "flux": c.flux.round(),
                "average": lux(c.average),
                "minimum": lux(c.minimum),
                "maximum": lux(c.maximum),
                "ratio": emergency::ratio(c.minimum, c.maximum).map(|v| rounded(v, 1)),
                "reached": e.lighting.open_area.then(|| emergency::open_meets(&c)),
                "high_risk_task_areas": tasks,
            }))
        })
        .collect();
    let asked: Vec<Value> = emergency::REQUIREMENTS.iter().map(|r| json!({ "place": r.key, "name": tr(r.name), "minimum": r.lux, "ratio": Some(r.ratio).filter(|v| *v > 0.0), "uniformity": Some(r.uniformity).filter(|v| *v > 0.0) })).collect();
    json!({ "required": asked, "escape_routes": routes, "rooms": rooms })
}

fn add_escape_route(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let ri = room_index(prj, a.req("room"))?;
        let e = &prj.layout.enclosures[ri];
        let given = a.points("points");
        let line = if given.is_empty() { emergency::first_line(e) } else { given };
        let outside = || tr_fmt!("Room {} stands on no level of a building: an escape route belongs to a level", e.name);
        let points = line.iter().map(|q| emergency::in_building(prj, ri, *q)).collect::<Option<Vec<_>>>().ok_or_else(outside)?;
        let id = emergency::add_route(prj, e.level, points, num_in(a, "width", 0.0, NO_MAX)?)?;
        if let Some(name) = a.str("name") {
            emergency::set_route(prj, id, |r| r.name = name.trim().to_string())?;
        }
        Ok(route_json(prj, id))
    })
}

/// An escape route with the values of the arguments.
fn route_values(a: &Args, mut r: EscapeRoute) -> Result<EscapeRoute, String> {
    if let Some(name) = a.str("name") {
        r.name = name.trim().to_string();
    }
    if let Some(width) = num_in(a, "width", 0.0, NO_MAX)? {
        r.width = width;
    }
    let all = a.points("points");
    if !all.is_empty() {
        r.points = all;
    }
    let at = match (a.num("x"), a.num("z")) {
        (Some(x), Some(z)) => Some([x, z]),
        (None, None) => None,
        _ => return Err(tr("Give x and z together").to_string()),
    };
    let count = r.points.len() as i64;
    let number = |name: &str| -> Result<Option<usize>, String> { Ok(int_in(a, name, 1, count)?.map(|n| n as usize)) };
    let (moved, after, gone) = (number("point")?, number("insert")?, number("remove")?);
    match (moved, after, at) {
        (Some(n), None, Some(q)) => r.points[n - 1] = q,
        (None, Some(n), Some(q)) => r.points.insert(n, q),
        (None, None, None) => {}
        _ => return Err(tr("Give x and z with the number of one point: the point that is moved or the point a new one is added after").to_string()),
    }
    if let Some(n) = gone {
        r.points.remove(n - 1);
    }
    Ok(r)
}

fn set_escape_route(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        let now = emergency::route(prj, id).cloned().ok_or_else(|| crate::coded(crate::ErrorKind::NotFound, tr_fmt!("No escape route {}", id)))?;
        let r = route_values(a, now)?;
        emergency::set_route(prj, id, |slot| *slot = r)?;
        Ok(route_json(prj, id))
    })
}

fn delete_escape_route(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let id = id_of(a)?;
        emergency::remove_route(prj, id)?;
        Ok(json!({ "deleted": id }))
    })
}

fn set_part_photometry(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let number = a.req("part");
        let light = if a.flag("remove") {
            None
        } else {
            let (Some(name), Some(content)) = (a.str("name"), a.str("content")) else {
                return Err(tr("Give the name and the text of the file, or remove").to_string());
            };
            Some(openecraft_core::parts::parse_photometry(name, content.as_bytes())?)
        };
        lighting::set_part_light(prj, number, light)?;
        Ok(part_json(prj, number))
    })
}

/// The light of part `number` of the project, as the commands answer.
pub fn part_json(prj: &Project, number: &str) -> Value {
    let Some(part) = openecraft_core::parts::project_part(prj, number) else { return Value::Null };
    let (light, source) = lighting::light_of(&part);
    let file = part.photometry.as_ref().map(|p| json!({ "name": p.name, "planes": p.c.len(), "angles": p.gamma.len(), "peak": p.max_intensity().round(), "power": p.power }));
    json!({ "part": part.number, "light": source.key(), "flux": light.map(|l| l.flux().round()), "photometry": file })
}

#[cfg(test)]
mod tests;
