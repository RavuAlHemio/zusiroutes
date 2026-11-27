use std::collections::HashMap;
use std::f64::consts::PI;

use ordered_float::NotNan;
use proj::Proj;


#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GeoLocation2 {
    pub latitude_degrees: NotNan<f64>,
    pub longitude_degrees: NotNan<f64>,
}
impl GeoLocation2 {
    pub fn with_altitude(&self, altitude_meters: NotNan<f64>) -> GeoLocation3 {
        GeoLocation3 {
            latitude_degrees: self.latitude_degrees,
            longitude_degrees: self.longitude_degrees,
            altitude_meters,
        }
    }

    pub fn with_altitude_opt(&self, altitude_meters: Option<NotNan<f64>>) -> GeoLocation23 {
        GeoLocation23 {
            latitude_degrees: self.latitude_degrees,
            longitude_degrees: self.longitude_degrees,
            altitude_meters,
        }
    }
}
impl From<GeoLocation3> for GeoLocation2 {
    fn from(value: GeoLocation3) -> Self {
        Self {
            latitude_degrees: value.latitude_degrees,
            longitude_degrees: value.longitude_degrees,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GeoLocation3 {
    pub latitude_degrees: NotNan<f64>,
    pub longitude_degrees: NotNan<f64>,
    pub altitude_meters: NotNan<f64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct GeoLocation23 {
    pub latitude_degrees: NotNan<f64>,
    pub longitude_degrees: NotNan<f64>,
    pub altitude_meters: Option<NotNan<f64>>,
}
impl GeoLocation23 {
    pub fn as_geo_location2(&self) -> GeoLocation2 {
        GeoLocation2 {
            latitude_degrees: self.latitude_degrees,
            longitude_degrees: self.longitude_degrees,
        }
    }

    pub fn as_geo_location3(&self) -> Option<GeoLocation3> {
        if let Some(altitude_meters) = self.altitude_meters {
            Some(GeoLocation3 {
                latitude_degrees: self.latitude_degrees,
                longitude_degrees: self.longitude_degrees,
                altitude_meters,
            })
        } else {
            None
        }
    }
}
impl From<GeoLocation2> for GeoLocation23 {
    fn from(value: GeoLocation2) -> Self {
        Self {
            latitude_degrees: value.latitude_degrees,
            longitude_degrees: value.longitude_degrees,
            altitude_meters: None,
        }
    }
}
impl From<GeoLocation3> for GeoLocation23 {
    fn from(value: GeoLocation3) -> Self {
        Self {
            latitude_degrees: value.latitude_degrees,
            longitude_degrees: value.longitude_degrees,
            altitude_meters: Some(value.altitude_meters),
        }
    }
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

    pub fn utm_to_lat_lon(&mut self, easting: f64, northing: f64, zone: u8, southern_hemisphere: bool) -> GeoLocation2 {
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
        GeoLocation2 {
            latitude_degrees: NotNan::new(lat_rad * 180.0 / PI).unwrap(),
            longitude_degrees: NotNan::new(lon_rad * 180.0 / PI).unwrap(),
        }
    }
}
