//! "Your services only" (logs/noise.ts): what a Cloud Logs read leaves out unless asked for
//! everything, as a Logging filter clause and in Cloud Monitoring's terms.

/// Resource types whose entries are infrastructure: load balancers, proxies, clusters, nodes.
const NOISY_RESOURCES: [&str; 7] = [
    "http_load_balancer",
    "l7_lb_rule",
    "internal_http_lb_rule",
    "tcp_ssl_proxy_rule",
    "k8s_cluster",
    "gke_cluster",
    "k8s_node",
];
/// Logs of requests a proxy in front of a service wrote, not the service.
const NOISY_LOGS: [&str; 3] = [
    "run.googleapis.com/requests",
    "appengine.googleapis.com/request_log",
    "events",
];
/// GKE's own namespaces.
const SYSTEM_NAMESPACES: [&str; 10] = [
    "kube-system",
    "kube-node-lease",
    "kube-public",
    "gke-managed-system",
    "gke-managed-cim",
    "gke-gmp-system",
    "gmp-system",
    "gmp-public",
    "istio-system",
    "config-management-system",
];
/// Sidecars and agents GKE runs beside a service.
const SYSTEM_CONTAINERS: [&str; 14] = [
    "cilium",
    "cilium-agent",
    "node-cache",
    "konnectivity-agent",
    "metrics-server",
    "fluentbit",
    "fluentbit-gke",
    "gke-metrics-agent",
    "kube-proxy",
    "event-exporter",
    "prometheus-to-sd",
    "istio-proxy",
    "envoy",
    "esp",
];

/// Any of `values`, in a filter's terms.
fn any(values: &[&str]) -> String {
    let quoted: Vec<String> = values.iter().map(|v| format!("\"{v}\"")).collect();
    format!("({})", quoted.join(" OR "))
}

/// What leaves out GKE's own namespaces and containers, in Logging's terms and in Monitoring's.
fn without_system() -> [String; 3] {
    [
        format!(
            "NOT resource.labels.namespace_name={}",
            any(&SYSTEM_NAMESPACES)
        ),
        "NOT resource.labels.namespace_name=~\"^gke-\"".into(),
        format!(
            "NOT resource.labels.container_name={}",
            any(&SYSTEM_CONTAINERS)
        ),
    ]
}

/// `OWN_SERVICES_FILTER`: the Logging clause that keeps only a person's own services' entries.
pub fn own_services_filter() -> String {
    let mut parts = vec![format!("NOT resource.type={}", any(&NOISY_RESOURCES))];
    parts.extend(
        NOISY_LOGS
            .iter()
            .map(|log| format!("NOT log_id(\"{log}\")")),
    );
    parts.push("NOT logName:\"cloudaudit.googleapis.com\"".into());
    parts.extend(without_system());
    parts.join(" AND ")
}

/// Whether entries of this resource type are infrastructure's, not a service's.
pub fn is_noisy(resource_type: &str) -> bool {
    NOISY_RESOURCES.contains(&resource_type)
}

/// `OWN_SERVICES_MONITORING`: the same leaving out for the log_entry_count metric, as
/// `monitoring_filter` reads it, but for the resource types (`is_noisy`), which Monitoring cannot negate.
pub fn own_services_counted() -> String {
    let mut parts = vec![
        format!("NOT metric.labels.log={}", any(&NOISY_LOGS)),
        "NOT metric.labels.log=~\"^cloudaudit.googleapis.com\"".into(),
    ];
    parts.extend(without_system());
    parts.join(" AND ")
}
