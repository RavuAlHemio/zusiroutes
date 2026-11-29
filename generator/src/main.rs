mod path_walk;
mod utm;


use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use bitflags::bitflags;
use clap::Parser;
use geojson::{GeoJson, Geometry, Position};
use ordered_float::NotNan;
use oxml::{Document, NodeId};

use crate::utm::{GeoLocation23, UtmProjector};


#[derive(Parser)]
struct Opts {
    #[arg(short, long)]
    pub output_geojson: PathBuf,

    pub zusi_routes_dirs: Vec<PathBuf>,
}


bitflags! {
    struct TrackSegmentFlags: u64 {
        const TUNNEL = (1 << 0);
        const NOT_A_TRACK = (1 << 1);
        const TRACK_SWITCH_KIT = (1 << 2);
        const NO_SHOULDER_RIGHT = (1 << 3);
        const NO_SHOULDER_LEFT = (1 << 4);
        const ETCS_TRUSTED_AREA = (1 << 5);
    }
}


#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct LineSegment {
    lower_point_index: usize,
    higher_point_index: usize,
}
impl LineSegment {
    pub fn new(one_point_index: usize, other_point_index: usize) -> Self {
        assert_ne!(one_point_index, other_point_index);
        if other_point_index < one_point_index {
            return Self::new(other_point_index, one_point_index);
        }
        Self {
            lower_point_index: one_point_index,
            higher_point_index: other_point_index,
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Line {
    point_indexes: Vec<usize>,
    first_index: usize,
    last_index: usize,
}
impl Line {
    pub fn first_index(&self) -> usize { self.first_index }
    pub fn last_index(&self) -> usize { self.last_index }

    pub fn merge_with(&mut self, other_line: &Line) -> bool {
        let first_first = self.first_index() == other_line.first_index();
        let first_last = self.first_index() == other_line.last_index();
        let last_first = self.last_index() == other_line.first_index();
        let last_last = self.last_index() == other_line.last_index();
        if !first_first && !first_last && !last_first && !last_last {
            return false;
        }
        let mut new_point_indexes = Vec::with_capacity(self.point_indexes.len() + other_line.point_indexes.len() - 1);
        if first_first {
            // A B C ++ A D E => E D A B C
            for index in other_line.point_indexes.iter().rev().copied() {
                new_point_indexes.push(index);
            }

            // skip one to make sure we don't copy A twice
            for index in self.point_indexes.iter().skip(1).copied() {
                new_point_indexes.push(index);
            }
        } else if first_last {
            // A B C ++ E D A => E D A B C
            for index in other_line.point_indexes.iter().copied() {
                new_point_indexes.push(index);
            }
            for index in self.point_indexes.iter().skip(1).copied() {
                new_point_indexes.push(index);
            }
        } else if last_first {
            // A B C ++ C D E => A B C D E
            for index in self.point_indexes.iter().copied() {
                new_point_indexes.push(index);
            }
            for index in other_line.point_indexes.iter().skip(1).copied() {
                new_point_indexes.push(index);
            }
        } else {
            assert!(last_last);
            // A B C ++ E D C => A B C D E
            for index in self.point_indexes.iter().copied() {
                new_point_indexes.push(index);
            }
            for index in other_line.point_indexes.iter().rev().skip(1).copied() {
                new_point_indexes.push(index);
            }
        }
        self.point_indexes.clear();
        self.point_indexes.append(&mut new_point_indexes);
        self.first_index = self.point_indexes[0];
        self.last_index = *self.point_indexes.last().unwrap();
        true
    }
}
impl From<LineSegment> for Line {
    fn from(value: LineSegment) -> Self {
        Self {
            point_indexes: vec![value.lower_point_index, value.higher_point_index],
            first_index: value.lower_point_index,
            last_index: value.higher_point_index,
        }
    }
}


trait DocExt {
    fn element_name_is(&self, element: NodeId, local_name: &str) -> bool;
    fn child_elements_named(&self, element: NodeId, local_name: &str) -> Vec<NodeId>;
    fn first_child_element_named(&self, element: NodeId, local_name: &str) -> Option<NodeId>;
}
impl DocExt for Document {
    fn element_name_is(&self, element: NodeId, local_name: &str) -> bool {
        match self.element_name(element) {
            Some(n) => {
                n.local == local_name && n.namespace.is_none()
            },
            None => false,
        }
    }

    fn child_elements_named(&self, element: NodeId, local_name: &str) -> Vec<NodeId> {
        self.children(element)
            .into_iter()
            .copied()
            .filter(|e| self.element_name_is(*e, local_name))
            .collect()
    }

    fn first_child_element_named(&self, element: NodeId, local_name: &str) -> Option<NodeId> {
        self.children(element)
            .into_iter()
            .copied()
            .filter(|e| self.element_name_is(*e, local_name))
            .nth(0)
    }
}

trait OptExt<T> {
    fn expect_do<F: FnOnce() -> String>(self, unwrapper: F) -> T;
}
impl<T> OptExt<T> for Option<T> {
    fn expect_do<F: FnOnce() -> String>(self, unwrapper: F) -> T {
        match self {
            Some(value) => value,
            None => {
                let answer = unwrapper();
                panic!("{}", answer);
            },
        }
    }
}

trait ResultExt<T, E> {
    fn expect_do<F: FnOnce(E) -> String>(self, unwrapper: F) -> T;
}
impl<T, E> ResultExt<T, E> for Result<T, E> {
    fn expect_do<F: FnOnce(E) -> String>(self, unwrapper: F) -> T {
        match self {
            Ok(value) => value,
            Err(e) => {
                let answer = unwrapper(e);
                panic!("{}", answer);
            },
        }
    }
}


fn process_route(
    route_file: &Path,
    projector: &mut UtmProjector,
    point_to_index: &mut HashMap<GeoLocation23, usize>,
    line_segments: &mut BTreeSet<LineSegment>,
) {
    let route_xml_string = match std::fs::read_to_string(&route_file) {
        Ok(rxs) => rxs,
        Err(e) => {
            panic!("failed to read route {}: {}", route_file.display(), e);
        },
    };
    let route_xml_str = route_xml_string
        .strip_prefix("\u{FEFF}")
        .unwrap_or(route_xml_string.as_str());

    let route_xml: Document = match oxml::parse(route_xml_str) {
        Ok(rx) => rx,
        Err(e) => {
            panic!("failed to parse route {} as XML: {}", route_file.display(), e);
        },
    };
    let root = route_xml.root_element().unwrap();
    let root_name = route_xml.element_name(root).unwrap();
    assert_eq!(root_name.local, "Zusi");
    assert_eq!(root_name.namespace, None);
    let route = route_xml
        .child_elements_named(root, "Strecke")
        .into_iter()
        .nth(0)
        .expect_do(|| format!("{}: /Zusi/Strecke element not found", route_file.display()));

    let utm = route_xml
        .child_elements_named(route, "UTM")
        .into_iter()
        .nth(0)
        .expect_do(|| format!("{}: /Zusi/Strecke/UTM element not found", route_file.display()));
    let easting_km: u64 = route_xml.attribute(utm, "UTM_WE")
        .expect_do(|| format!("{}: /Zusi/Strecke/UTM/@UTM_WE attribute not found", route_file.display()))
        .parse()
        .expect_do(|_| format!("{}: /Zusi/Strecke/UTM/@UTM_WE attribute not parseable as u64", route_file.display()));
    let easting_m = match NotNan::new((easting_km * 1000) as f64) {
        Ok(em) => em,
        Err(_) => panic!("{}: /Zusi/Strecke/UTM/@UTM_WE in meters is NaN", route_file.display()),
    };
    let northing_km: u64 = route_xml.attribute(utm, "UTM_NS")
        .expect_do(|| format!("{}: /Zusi/Strecke/UTM/@UTM_NS attribute not found", route_file.display()))
        .parse()
        .expect_do(|_| format!("{}: /Zusi/Strecke/UTM/@UTM_NS attribute not parseable as u64", route_file.display()));
    let northing_m = match NotNan::new((northing_km * 1000) as f64) {
        Ok(nm) => nm,
        Err(_) => panic!("{}: /Zusi/Strecke/UTM/@UTM_NS in meters is NaN", route_file.display()),
    };
    let utm_zone: u8 = route_xml.attribute(utm, "UTM_Zone")
        .expect_do(|| format!("{}: /Zusi/Strecke/UTM/@UTM_Zone attribute not found", route_file.display()))
        .parse()
        .expect_do(|_| format!("{}: /Zusi/Strecke/UTM/@UTM_Zone attribute not parseable as u8", route_file.display()));

    let route_elems = route_xml
        .child_elements_named(route, "StrElement");
    for route_elem in route_elems {
        let flags_str = route_xml
            .attribute(route_elem, "Fkt")
            .unwrap_or("0");
        let flags_u64: u64 = flags_str.parse().unwrap();
        let flags = TrackSegmentFlags::from_bits_retain(flags_u64);
        if flags.contains(TrackSegmentFlags::NOT_A_TRACK) {
            // aaaand skip
            continue;
        }

        let green_elem = route_xml
            .first_child_element_named(route_elem, "g")
            .expect_do(|| format!("{}: /Zusi/Strecke/StrElement is missing a ./g", route_file.display()));
        let blue_elem = route_xml
            .first_child_element_named(route_elem, "b")
            .expect_do(|| format!("{}: /Zusi/Strecke/StrElement is missing a ./b", route_file.display()));

        let mut gxyz_bxyz = Vec::with_capacity(6);
        for (letter, elem_id) in [("g", green_elem), ("b", blue_elem)] {
            for attrib_name in ["X", "Y", "Z"] {
                let value_str_opt = route_xml
                    .attribute(elem_id, attrib_name);
                let value_not_nan = match value_str_opt {
                    Some(value_str) => {
                        let value: f64 = match value_str.parse() {
                            Ok(v) => v,
                            Err(_) => panic!(
                                "{}: /Zusi/Strecke/StrElement/{}/@{} ({:?}) is not parseable as f64",
                                route_file.display(), letter, attrib_name, value_str,
                            ),
                        };
                        match NotNan::new(value) {
                            Ok(vnn) => Some(vnn),
                            Err(_) => panic!(
                                "{}: /Zusi/Strecke/StrElement/{}/@{} ({}) is NaN",
                                route_file.display(), letter, attrib_name, value,
                            ),
                        }
                    },
                    None => None,
                };
                gxyz_bxyz.push(value_not_nan);
            }
        }
        let green_x = gxyz_bxyz[0].unwrap_or(NotNan::default());
        let green_y = gxyz_bxyz[1].unwrap_or(NotNan::default());
        let green_z = gxyz_bxyz[2];
        let blue_x = gxyz_bxyz[3].unwrap_or(NotNan::default());
        let blue_y = gxyz_bxyz[4].unwrap_or(NotNan::default());
        let blue_z = gxyz_bxyz[5];

        let green_easting = easting_m + green_x;
        let green_northing = northing_m + green_y;
        let green_location2 = projector.utm_to_lat_lon(*green_easting, *green_northing, utm_zone, false);
        let green_location23 = green_location2.with_altitude_opt(green_z);

        let blue_easting = easting_m + blue_x;
        let blue_northing = northing_m + blue_y;
        let blue_location2 = projector.utm_to_lat_lon(*blue_easting, *blue_northing, utm_zone, false);
        let blue_location23 = blue_location2.with_altitude_opt(blue_z);

        let green_new_index = point_to_index.len();
        let green_index = *point_to_index
            .entry(green_location23)
            .or_insert(green_new_index);

        let blue_new_index = point_to_index.len();
        let blue_index = *point_to_index
            .entry(blue_location23)
            .or_insert(blue_new_index);

        line_segments.insert(LineSegment::new(green_index, blue_index));
    }
}


fn merge_sequential(lines: &mut Vec<Line>) -> bool {
    let new_lines = Vec::with_capacity(lines.len());
    let old_lines = std::mem::replace(lines, new_lines);
    let mut lines_iter = old_lines.into_iter();
    let Some(mut current_line) = lines_iter.next() else {
        // empty list
        return false;
    };

    let mut merged_something = false;
    while let Some(next_line) = lines_iter.next() {
        // can merge?
        if current_line.merge_with(&next_line) {
            // yes
            // next_line has now become part of current_line
            // we can drop next_line and continue with the next entry
            merged_something = true;
        } else {
            // no
            // stow away current_line and let next_line become current_line
            lines.push(current_line);
            current_line = next_line;
        }
    }

    // stow away final current_line
    lines.push(current_line);

    merged_something
}

fn merge_once_any_distance(lines: &mut Vec<Option<Line>>) -> usize {
    let mut merge_count = 0;
    for i in 0..lines.len() {
        let line_i_opt = unsafe { &mut *(&raw mut lines[i]) };
        let Some(line_i) = line_i_opt else { continue };
        for j in i+1..lines.len() {
            // SAFETY: j is always strictly greater than i, so line_i and line_j never overlap
            let line_j_opt = unsafe { &mut *(&raw mut lines[j]) };
            let Some(line_j) = line_j_opt else { continue };

            if line_i.merge_with(line_j) {
                // line_i now also contains line_j, which obviates the need for j
                *line_j_opt = None;
                merge_count += 1;
            }
        }
    }
    merge_count
}


fn main() {
    let opts = Opts::parse();

    let mut projector = UtmProjector::new();
    let mut point_to_index: HashMap<GeoLocation23, usize> = HashMap::new();
    let mut line_segments = BTreeSet::new();

    let start_time = Instant::now();

    // collect line segments
    for route_dir in &opts.zusi_routes_dirs {
        let route_files: Vec<PathBuf> = crate::path_walk::PathWalker::new(route_dir)
            .flat_map(|pws| pws.unwrap().files)
            .map(|de| de.path())
            .filter(|p| p.extension().map(|ext| ext == "st3").unwrap_or(false))
            .collect();
        for route_file in route_files {
            println!("{}", route_file.display());
            process_route(&route_file, &mut projector, &mut point_to_index, &mut line_segments);
        }
    }

    let mut lines: Vec<Line> = line_segments
        .into_iter()
        .map(|ls| ls.into())
        .collect();

    // merge
    println!("[{}] {} lines", (Instant::now() - start_time).as_secs_f64(), lines.len());
    let mut last_output_count = lines.len();
    // merge neighbors as long as that does anything
    while merge_sequential(&mut lines) {
        if last_output_count - lines.len() >= 1024 {
            println!("[{}] {} lines", (Instant::now() - start_time).as_secs_f64(), lines.len());
            last_output_count = lines.len();
        }
    }

    // now the longer-distance merges
    let mut lines_with_holes: Vec<Option<Line>> = lines
        .into_iter()
        .map(|l| Some(l))
        .collect();

    while merge_once_any_distance(&mut lines_with_holes) > 0 {
        let line_count = lines_with_holes.iter()
            .filter(|lwh| lwh.is_some())
            .count();
        println!("[{}] {} lines", (Instant::now() - start_time).as_secs_f64(), line_count);
    }

    lines = lines_with_holes
        .into_iter()
        .filter_map(|l_opt| l_opt)
        .collect();

    println!("[{}] c'est fini", (Instant::now() - start_time).as_secs_f64());

    // collect as GeoJSON
    let index_to_point: HashMap<usize, GeoLocation23> = point_to_index.iter()
        .map(|(pt, idx)| (*idx, *pt))
        .collect();
    let mut line_strings: Vec<Vec<Position>> = Vec::with_capacity(lines.len());
    for line in &lines {
        let mut line_string: Vec<Position> = Vec::with_capacity(line.point_indexes.len());
        for point_index in &line.point_indexes {
            let point = index_to_point.get(point_index).unwrap();
            let position: Position = (point.longitude_degrees.into_inner(), point.latitude_degrees.into_inner())
                .into();
            line_string.push(position);
        }
        line_strings.push(line_string);
    }
    let mls = Geometry::new_multi_line_string(line_strings);
    let gj = GeoJson::Geometry(mls);
    let gj_string = serde_json::to_string(&gj)
        .expect("failed to serialize GeoJSON structure to JSON?!");
    std::fs::write(&opts.output_geojson, gj_string.as_bytes())
        .expect("failed to write out GeoJSON structure");
}
