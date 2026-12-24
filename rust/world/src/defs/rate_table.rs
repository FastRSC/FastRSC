use crate::shape::Dump;

/// A success chance per level, from level 0: upstream's precomputed `double[]` rate tables.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RateTable {
    rates: Vec<f64>,
}

impl RateTable {
    pub fn new(rates: Vec<f64>) -> RateTable {
        RateTable { rates }
    }

    pub fn size(&self) -> usize {
        self.rates.len()
    }

    pub fn rate(&self, level: usize) -> f64 {
        self.rates[level]
    }

    pub fn to_array(&self) -> Vec<f64> {
        self.rates.clone()
    }
}

impl Dump for RateTable {
    fn dump(&self, out: &mut String) {
        self.rates.dump(out);
    }
}
