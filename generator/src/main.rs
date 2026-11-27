mod path_walk;
mod utm;


use std::path::{Path, PathBuf};

use clap::Parser;
use ordered_float::NotNan;
use oxml::{Document, NodeId};

use crate::utm::UtmProjector;


#[derive(Parser)]
struct Opts {
    pub zusi_routes_dir: PathBuf,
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


fn process_route(route_file: &Path, projector: &mut UtmProjector) {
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

        println!("{:?}", green_location23);
        println!("{:?}", blue_location23);
    }
}


fn main() {
    let opts = Opts::parse();

    let mut projector = UtmProjector::new();

    let route_files: Vec<PathBuf> = crate::path_walk::PathWalker::new(&opts.zusi_routes_dir)
        .flat_map(|pws| pws.unwrap().files)
        .map(|de| de.path())
        .filter(|p| p.extension().map(|ext| ext == "st3").unwrap_or(false))
        .collect();
    for route_file in route_files {
        process_route(&route_file, &mut projector);
    }
}
