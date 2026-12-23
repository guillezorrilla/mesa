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

fn quoted(values: &[&str], sep: &str) -> String {
    values
        .iter()
        .map(|v| format!("\"{v}\""))
        .collect::<Vec<_>>()
        .join(sep)
}

/// `OWN_SERVICES_FILTER`: the Logging clause that keeps only a person's own services' entries.
pub fn own_services_filter() -> String {
    let any = |values: &[&str]| format!("({})", quoted(values, " OR "));
    let mut parts = vec![format!("NOT resource.type={}", any(&NOISY_RESOURCES))];
    parts.extend(
        NOISY_LOGS
            .iter()
            .map(|log| format!("NOT log_id(\"{log}\")")),
    );
    parts.push("NOT logName:\"cloudaudit.googleapis.com\"".into());
    parts.push(format!(
        "NOT resource.labels.namespace_name={}",
        any(&SYSTEM_NAMESPACES)
    ));
    parts.push("NOT resource.labels.namespace_name=~\"^gke-\"".into());
    parts.push(format!(
        "NOT resource.labels.container_name={}",
        any(&SYSTEM_CONTAINERS)
    ));
    parts.join(" AND ")
}

/// `OWN_SERVICES_MONITORING`: the same leaving out for the log_entry_count metric.
pub fn own_services_monitoring() -> String {
    let list = |values: &[&str]| format!("one_of({})", quoted(values, ", "));
    [
        format!("NOT resource.type = {}", list(&NOISY_RESOURCES)),
        format!("NOT metric.labels.log = {}", list(&NOISY_LOGS)),
        "NOT metric.labels.log = starts_with(\"cloudaudit.googleapis.com\")".into(),
        format!(
            "NOT resource.labels.namespace_name = {}",
            list(&SYSTEM_NAMESPACES)
        ),
        "NOT resource.labels.namespace_name = starts_with(\"gke-\")".into(),
        format!(
            "NOT resource.labels.container_name = {}",
            list(&SYSTEM_CONTAINERS)
        ),
    ]
    .join(" AND ")
}
