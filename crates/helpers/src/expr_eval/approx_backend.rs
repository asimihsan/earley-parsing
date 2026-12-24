// Copyright 2026 Asim Ihsan
// SPDX-License-Identifier: MPL-2.0

use super::{ApproxPolicy, ApproxRounding, EvalErrorCode};
use astro_float::{BigFloat, Consts, RoundingMode};
use core::num::FpCategory;

/// Helper-owned approximation backend abstraction for non-rational operations.
pub trait ApproxPowBackend {
    /// Evaluate `base^exponent` using approximation policy.
    fn pow(&mut self, base: f64, exponent: f64, policy: ApproxPolicy)
    -> Result<f64, EvalErrorCode>;
}

/// Default approximation backend powered by `astro-float`.
pub struct AstroFloatApproxBackend {
    consts: Consts,
}

impl AstroFloatApproxBackend {
    pub fn new() -> Result<Self, EvalErrorCode> {
        let consts = Consts::new().map_err(|_| EvalErrorCode::NonFiniteResult)?;
        Ok(Self { consts })
    }
}

impl ApproxPowBackend for AstroFloatApproxBackend {
    fn pow(
        &mut self,
        base: f64,
        exponent: f64,
        policy: ApproxPolicy,
    ) -> Result<f64, EvalErrorCode> {
        let precision = usize::try_from(policy.precision_bits.max(1))
            .map_err(|_| EvalErrorCode::NonFiniteResult)?;
        let rounding = map_rounding_mode(policy.rounding);

        let base = BigFloat::from_f64(base, precision);
        let exponent = BigFloat::from_f64(exponent, precision);
        let result = base.pow(&exponent, precision, rounding, &mut self.consts);

        match result.classify() {
            FpCategory::Nan | FpCategory::Infinite => Err(EvalErrorCode::NonFiniteResult),
            FpCategory::Normal | FpCategory::Subnormal | FpCategory::Zero => {
                let repr = result.to_string();
                repr.parse::<f64>()
                    .map_err(|_| EvalErrorCode::NonFiniteResult)
            }
        }
    }
}

const fn map_rounding_mode(rounding: ApproxRounding) -> RoundingMode {
    match rounding {
        ApproxRounding::ToEven => RoundingMode::ToEven,
    }
}
