use std::{f64::consts::PI, sync::LazyLock};

use ordered_float::NotNan;

use crate::wgs84;


static UTM_PRELIMINARIES: LazyLock<UtmPreliminaries> = LazyLock::new(|| {
    let f = wgs84::INVERSE_FLATTENING.recip();
    let n = f / (2.0 - f);
    let capital_a =
        (wgs84::RADIUS_EQUATOR_KM / (1.0 + n))
        * (
            1.0
            + (n.powi(2) / 4.0)
            + (n.powi(4) / 64.0)
        );

    let alpha_1 =
        (n / 2.0)
        - (2.0 * n.powi(2) / 3.0)
        + (5.0 * n.powi(3) / 16.0);
    let alpha_2 =
        (13.0 * n.powi(2) / 48.0)
        - (3.0 * n.powi(3) / 5.0);
    let alpha_3 =
        61.0 * n.powi(3) / 240.0;

    let beta_1 =
        (n / 2.0)
        - (2.0 * n.powi(2) / 3.0)
        + (37.0 * n.powi(3) / 96.0);
    let beta_2 =
        (n.powi(2) / 48.0)
        + (n.powi(3) / 15.0);
    let beta_3 =
        17.0 * n.powi(3) / 480.0;

    let delta_1 =
        (2.0 * n)
        - (2.0 * n.powi(2) / 3.0)
        - (2.0 * n.powi(3));
    let delta_2 =
        (7.0 * n.powi(2) / 3.0)
        - (8.0 * n.powi(3) / 5.0);
    let delta_3 =
        56.0 * n.powi(3) / 15.0;

    UtmPreliminaries {
        n: NotNan::new(n).unwrap(),
        capital_a: NotNan::new(capital_a).unwrap(),
        alphas: [
            NotNan::new(alpha_1).unwrap(),
            NotNan::new(alpha_2).unwrap(),
            NotNan::new(alpha_3).unwrap(),
        ],
        betas: [
            NotNan::new(beta_1).unwrap(),
            NotNan::new(beta_2).unwrap(),
            NotNan::new(beta_3).unwrap(),
        ],
        deltas: [
            NotNan::new(delta_1).unwrap(),
            NotNan::new(delta_2).unwrap(),
            NotNan::new(delta_3).unwrap(),
        ],
    }
});


#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct GeoCoordinates {
    pub latitude_deg: NotNan<f64>,
    pub longitude_deg: NotNan<f64>,
}
impl GeoCoordinates {
    pub fn new_lat_lon(latitude_deg: f64, longitude_deg: f64) -> Option<Self> {
        let ret = Self {
            latitude_deg: NotNan::new(latitude_deg).ok()?,
            longitude_deg: NotNan::new(longitude_deg).ok()?,
        };
        Some(ret)
    }

    pub fn new_lat_lon_rad(latitude_rad: f64, longitude_rad: f64) -> Option<Self> {
        let ret = Self {
            latitude_deg: NotNan::new(rad2deg(latitude_rad)).ok()?,
            longitude_deg: NotNan::new(rad2deg(longitude_rad)).ok()?,
        };
        Some(ret)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct UtmPreliminaries {
    pub n: NotNan<f64>,
    pub capital_a: NotNan<f64>,
    pub alphas: [NotNan<f64>; 3],
    pub betas: [NotNan<f64>; 3],
    pub deltas: [NotNan<f64>; 3],
}
impl UtmPreliminaries {
    pub fn n(&self) -> f64 { *self.n }
    pub fn capital_a(&self) -> f64 { *self.capital_a }
    pub fn alphas(&self) -> [f64; 3] {
        [
            *self.alphas[0],
            *self.alphas[1],
            *self.alphas[2],
        ]
    }
    pub fn betas(&self) -> [f64; 3] {
        [
            *self.betas[0],
            *self.betas[1],
            *self.betas[2],
        ]
    }
    pub fn deltas(&self) -> [f64; 3] {
        [
            *self.deltas[0],
            *self.deltas[1],
            *self.deltas[2],
        ]
    }
}


fn deg2rad(deg: f64) -> f64 {
    deg * PI / 180.0
}

fn rad2deg(rad: f64) -> f64 {
    rad * 180.0 / PI
}


pub(crate) fn utm_to_lat_lon(zone: u8, easting: f64, northing: f64, southern_hemisphere: bool) -> GeoCoordinates {
    let prel = *UTM_PRELIMINARIES;
    panic!("deltas: {:?}", prel.deltas());

    let northing_zero = if southern_hemisphere {
        10_000.0
    } else {
        0.0
    };
    let easting_zero = 500.0;
    let k0 = 0.9996;

    let xi = (northing - northing_zero) / (k0 * prel.capital_a());
    let eta = (easting - easting_zero) / (k0 * prel.capital_a());

    let mut xi_prime = xi;
    for (j, beta) in (1..=3).zip(prel.betas()) {
        xi_prime -= beta * (2.0 * (j as f64) * xi).sin() * (2.0 * (j as f64) * eta).cosh();
    }

    let mut eta_prime = eta;
    for (j, beta) in (1..=3).zip(prel.betas()) {
        eta_prime -= beta * (2.0 * (j as f64) * xi).cos() * (2.0 * (j as f64) * eta).sinh();
    }

    /*
    let mut sigma_prime = 1.0;
    for (j, beta) in (1..=3).zip(prel.betas()) {
        sigma_prime -= 2.0 * (j as f64) * beta * (2.0 * (j as f64) * xi).cos() * (2.0 * (j as f64) * eta).cosh();
    }

    let mut tau_prime = 0.0;
    for (j, beta) in (1..=3).zip(prel.betas()) {
        tau_prime += 2.0 * (j as f64) * beta * (2.0 * (j as f64) * xi).sin() * (2.0 * (j as f64) * eta).sinh();
    }
    */

    let chi = (xi_prime.sin() / eta_prime.cosh()).asin();

    let mut phi = chi;
    for (j, delta) in (1..=3).zip(prel.deltas()) {
        phi += delta * (2.0 * (j as f64) * chi).sin();
    }

    let lambda0 = ((zone as f64) * deg2rad(6.0)) - deg2rad(183.0);
    let lambda = lambda0 + (eta_prime.sinh() / xi_prime.cos()).atan();

    /*
    let k_left = (k0 * prel.capital_a()) / wgs84::RADIUS_EQUATOR_KM;

    let k_sqrt_brace = 1.0 + ((1.0 - prel.n()) / (1.0 + prel.n()) * phi.tan()).powi(2);
    let k_sqrt_fraction: f64 = (xi_prime.cos().powi(2) + eta_prime.sinh().powi(2)) / (sigma_prime.powi(2) + tau_prime.pow(2));

    let k = k_left * (k_sqrt_brace * k_sqrt_fraction).sqrt();

    let hemi = if southern_hemisphere {
        -1.0
    } else {
        1.0
    };

    let gamma_atan_numer = tau_prime + (sigma_prime * xi_prime.tan() * eta_prime.tanh());
    let gamma_atan_denom = sigma_prime - (tau_prime * xi_prime.tan() * eta_prime.tanh());
    let gamma = hemi * (gamma_atan_numer / gamma_atan_denom).atan();
    */

    GeoCoordinates::new_lat_lon_rad(phi, lambda)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use crate::utm::GeoCoordinates;
    use super::utm_to_lat_lon;

    #[test]
    fn test_utm_to_lat_lon() {
        // test vectors "borrowed" from https://github.com/icholy/utm/blob/master/utm_test.go

        /*
        {
            name:      "Aachen, Germany",
            latitude:  50.77535,
            longitude: 6.08389,
            easting:   294408.917,
            northing:  5628897.997,
            zone:      Zone{Number: 32, Letter: 'U', North: true},
        },
        {
            name:      "New York, USA",
            latitude:  40.71435,
            longitude: -74.00597,
            easting:   583959.959,
            northing:  4507523.087,
            zone:      Zone{Number: 18, Letter: 'T', North: true},
        },
        {
            name:      "Wellington, New Zealand",
            latitude:  -41.28646,
            longitude: 174.77624,
            easting:   313784.305,
            northing:  5427057.321,
            zone:      Zone{Number: 60, Letter: 'G', North: false},
        },
        {
            name:      "Capetown, South Africa",
            latitude:  -33.92487,
            longitude: 18.42406,
            easting:   261877.816,
            northing:  6243185.589,
            zone:      Zone{Number: 34, Letter: 'H', North: false},
        },
        {
            name:      "Mendoza, Argentina",
            latitude:  -32.89018,
            longitude: -68.84405,
            easting:   514586.227,
            northing:  6360876.824,
            zone:      Zone{Number: 19, Letter: 'H', North: false},
        },
        {
            name:      "Fairbanks, Alaska, USA",
            latitude:  64.83778,
            longitude: -147.71639,
            easting:   466013.272,
            northing:  7190568,
            zone:      Zone{Number: 6, Letter: 'W', North: true},
        },
        {
            name:      "Ben Nevis, Scotland, UK",
            latitude:  56.79680,
            longitude: -5.00601,
            easting:   377485.765,
            northing:  6296561.854,
            zone:      Zone{Number: 30, Letter: 'V', North: true},
        },
        */

        // Aachen
        assert_eq!(
            utm_to_lat_lon(32, 294408.917, 5628897.997, false),
            GeoCoordinates::new_lat_lon(50.77535, 6.08389).unwrap(),
        )
    }
}
