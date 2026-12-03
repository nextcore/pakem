//! Serde helpers untuk serialisasi/deserialisasi tipe SQL variatif (terutama MSSQL Tiberius `DATETIME` & `DECIMAL`/`NUMERIC`).
//!
//! Contoh pemakaian:
//! ```rust
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct Transaksi {
//!     #[serde(with = "pakem::sql::datetime_string")]
//!     pub tanggal: String,
//!     #[serde(with = "pakem::sql::flexible_f64")]
//!     pub nominal: f64,
//! }
//! ```

pub mod datetime_string {
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(val: &str, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(val)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum RawDate {
            Str(String),
            Null,
        }
        match RawDate::deserialize(deserializer)? {
            RawDate::Null => Ok(String::new()),
            RawDate::Str(s) => Ok(s),
        }
    }

    pub mod option {
        use serde::{self, Deserialize, Deserializer, Serializer};

        pub fn serialize<S>(val: &Option<String>, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            match val {
                Some(s) => serializer.serialize_str(s),
                None => serializer.serialize_none(),
            }
        }

        pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
        where
            D: Deserializer<'de>,
        {
            Option::<String>::deserialize(deserializer)
        }
    }
}

pub mod flexible_f64 {
    use serde::{self, Deserialize, Deserializer, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum NumOrStr {
        Float(f64),
        Int(i64),
        Str(String),
        Null,
    }

    pub fn serialize<S>(val: &f64, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_f64(*val)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<f64, D::Error>
    where
        D: Deserializer<'de>,
    {
        match NumOrStr::deserialize(deserializer)? {
            NumOrStr::Float(v) => Ok(v),
            NumOrStr::Int(v) => Ok(v as f64),
            NumOrStr::Str(s) => {
                let trimmed = s.trim();
                if trimmed.is_empty() {
                    return Ok(0.0);
                }
                trimmed
                    .parse::<f64>()
                    .map_err(|e| serde::de::Error::custom(format!("Gagal parse f64 dari '{}': {}", s, e)))
            }
            NumOrStr::Null => Ok(0.0),
        }
    }

    pub mod option {
        use super::NumOrStr;
        use serde::{self, Deserialize, Deserializer, Serializer};

        pub fn serialize<S>(val: &Option<f64>, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            match val {
                Some(v) => serializer.serialize_f64(*v),
                None => serializer.serialize_none(),
            }
        }

        pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<f64>, D::Error>
        where
            D: Deserializer<'de>,
        {
            match Option::<NumOrStr>::deserialize(deserializer)? {
                None | Some(NumOrStr::Null) => Ok(None),
                Some(NumOrStr::Float(v)) => Ok(Some(v)),
                Some(NumOrStr::Int(v)) => Ok(Some(v as f64)),
                Some(NumOrStr::Str(s)) => {
                    let trimmed = s.trim();
                    if trimmed.is_empty() {
                        Ok(None)
                    } else {
                        trimmed
                            .parse::<f64>()
                            .map(Some)
                            .map_err(|e| serde::de::Error::custom(format!("Gagal parse f64 dari '{}': {}", s, e)))
                    }
                }
            }
        }
    }
}
