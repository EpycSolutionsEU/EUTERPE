/**
 * Translation keys for the feature identifiers and invoice states the server
 * can return.
 */

/** Translation keys for the feature identifiers the server can grant. */
export const FEATURE_KEYS: Record<string, string> = {
  "cloud.sync": "feature.cloudSync",
  "mixer.profiles.unlimited": "feature.profilesUnlimited",
  "remote.devices.unlimited": "feature.remoteUnlimited",
  "metering.advanced": "feature.advancedMetering",
  "routing.advanced": "feature.advancedRouting",
  "billing.invoices": "feature.invoices",
};

/** Translation keys for the invoice states the server can return. */
export const INVOICE_KEYS: Record<string, string> = {
  paid: "billing.invoice.paid",
  open: "billing.invoice.open",
  void: "billing.invoice.void",
  refunded: "billing.invoice.refunded",
};
