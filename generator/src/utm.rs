use std::collections::HashMap;
use std::f64::consts::PI;

use ordered_float::NotNan;
use proj::Proj;


#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GeoLocation {
    pub latitude_degrees: NotNan<f64>,
    pub longitude_degrees: NotNan<f64>,
}

pub struct UtmProjector {
    projector_cache: HashMap<(u8, bool), Proj>,
}
impl UtmProjector {
    pub fn new() -> Self {
        Self {
            projector_cache: HashMap::new(),
        }
    }

    pub fn utm_to_lat_lon(&mut self, easting: f64, northing: f64, zone: u8, southern_hemisphere: bool) -> GeoLocation {
        assert!(zone >= 1 && zone <= 60);

        let projector = self.projector_cache
            .entry((zone, southern_hemisphere))
            .or_insert_with(|| {
                let proj_string = format!(
                    "+proj=utm +zone={}{} +ellps=WGS84 +datum=WGS84 +units=m +no_defs",
                    zone,
                    if southern_hemisphere { ", +south" } else { "" },
                );
                Proj::new(&proj_string)
                    .expect("failed to create projector")
            });

        let (lon_rad, lat_rad) = projector.project((easting, northing), true)
            .expect("failed to project");
        GeoLocation {
            latitude_degrees: NotNan::new(lat_rad * 180.0 / PI).unwrap(),
            longitude_degrees: NotNan::new(lon_rad * 180.0 / PI).unwrap(),
        }
    }
}
