mod utm;


use proj::Proj;

use crate::utm::UtmProjector;


fn main() {
    /*
        {
            name:      "Aachen, Germany",
            latitude:  50.77535,
            longitude: 6.08389,
            easting:   294408.917,
            northing:  5628897.997,
            zone:      Zone{Number: 32, Letter: 'U', North: true},
        },
    */
    let mut proj = UtmProjector::new();
    let result = proj.utm_to_lat_lon(294408.917, 5628897.997, 32, false);
    println!("{:?}", result);
}
