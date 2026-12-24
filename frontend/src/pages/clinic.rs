//! Role-aware pages for the extended clinic modules.
use std::collections::{BTreeMap, BTreeSet};
use randevum_shared::Role;
use serde_json::Value;
use yew::prelude::*;
use yew_router::prelude::*;
use wasm_bindgen_futures::spawn_local;
use crate::app::Route;
use crate::components::{Input, PageHeader, Alert, view_fetch};
use crate::hooks::{use_api, use_current_session, use_fetch};

pub fn modules(role: Role) -> &'static [(&'static str, &'static str)] {
    use Role::*;
    match role {
        Admin => &[("departments","Departments"),("links","Account links"),("assignments","Nurse assignments"),("billing-appointments","Billing appointments"),("payments","Payments")],
        Receptionist => &[("departments","Departments"),("assignments","Nurse assignments")],
        Doctor => &[("schedule","My appointments"),("records","Medical records"),("prescriptions","Prescriptions")],
        Nurse => &[("schedule","Assigned appointments"),("records","Nursing records")],
        Accountant => &[("billing-appointments","Billing appointments"),("payments","Payments")],
        Patient => &[("schedule","My appointments"),("directory","Doctor directory"),("prescriptions","My prescriptions"),("payments","My payments")],
    }
}

#[function_component]
pub fn RoleDashboard() -> Html {
    let session = use_current_session();
    let role = session.user.role;
    let primary = if role == Role::Accountant { "payments" } else { "schedule" };
    let (data, _) = use_fetch::<Vec<Value>>(Some(format!("/api/clinic/{primary}")));
    html! {
        <>
            <PageHeader title={format!("{} dashboard",role.label())} subtitle={Some(AttrValue::from(format!("Welcome, {}",session.user.full_name)))} />
            <div class="stats">
                {for modules(role).iter().map(|(module,label)| html! {
                    <Link<Route> to={Route::Clinic{module:(*module).into()}} classes="stat card clinic-shortcut">
                        <strong>{*label}</strong><span class="muted">{"Open module"}</span>
                    </Link<Route>>
                })}
            </div>
            <section class="card">
                <h2>{if role==Role::Accountant {"Payment summary"} else {"Your schedule"}}</h2>
                {view_fetch(&data, |rows| html! {
                    <><p>{format!("{} records",rows.len())}</p><RecordTable rows={rows.clone()}/></>
                })}
            </section>
        </>
    }
}

#[derive(Properties, PartialEq)]
pub struct ClinicProps { pub module: String }

#[function_component]
pub fn Clinic(props: &ClinicProps) -> Html {
    let role=use_current_session().user.role;
    let (data,reload)=use_fetch::<Vec<Value>>(Some(format!("/api/clinic/{}",props.module)));
    let Some((_,title))=modules(role).iter().find(|(module,_)| *module==props.module.as_str()) else {
        return html!{<div class="alert error">{"Access denied"}</div>};
    };
    let forms = form_specs(&props.module,role);
    html! {
        <>
            <PageHeader title={*title}>
                <button class="btn" onclick={reload.reform(|_:MouseEvent|())}>{"Refresh"}</button>
            </PageHeader>
            <section class="card">
                {view_fetch(&data, |rows| html!{<RecordTable rows={rows.clone()}/>})}
            </section>
            {for forms.into_iter().map(|(action,title,fields)|html!{
                <EntryForm key={format!("{action}-{title}")} action={action} title={title} fields={fields.iter().map(|(k,l)|((*k).to_owned(),(*l).to_owned())).collect::<Vec<_>>()} reload={reload.clone()}/>
            })}
        </>
    }
}

type Spec = (&'static str, &'static str, &'static [(&'static str,&'static str)]);
fn form_specs(module:&str,role:Role)->Vec<Spec> {
    use Role::*;
    match (module,role) {
        ("departments",Admin)=>vec![("departments","Add department",&[("name","Name"),("description","Description")])],
        ("links",Admin)=>vec![
            ("doctor-link","Connect doctor account",&[("profile_id","Doctor profile ID"),("user_id","Doctor account ID")]),
            ("patient-link","Connect patient account",&[("profile_id","Patient profile ID"),("user_id","Patient account ID")]),
            ("department-link","Assign doctor to department",&[("doctor_id","Doctor profile ID"),("department_id","Department ID")])],
        ("assignments",Admin|Receptionist)=>vec![("assignments","Assign nurse",&[("appointment_id","Appointment ID"),("nurse_user_id","Nurse account ID")])],
        ("schedule",Doctor)=>vec![("complete","Complete appointment",&[("appointment_id","My appointment ID")])],
        ("schedule",Patient)=>vec![
            ("book","Request appointment",&[("doctor_id","Doctor ID (see Doctor directory)"),("starts_at","Start (YYYY-MM-DDTHH:MM)"),("ends_at","End (YYYY-MM-DDTHH:MM)")]),
            ("cancel","Cancel future appointment",&[("appointment_id","My appointment ID")])],
        ("records",Doctor)=>vec![("records","Save medical record",&[("appointment_id","Appointment ID (from My appointments)"),("diagnosis","Diagnosis"),("symptoms","Symptoms"),("treatment","Treatment notes")])],
        ("records",Nurse)=>vec![("records","Save nursing notes",&[("appointment_id","Assigned appointment ID"),("nursing_notes","Nursing notes")])],
        ("prescriptions",Doctor)=>vec![
            ("prescriptions","Create draft prescription",&[("medical_record_id","Medical record ID"),("instructions","Instructions")]),
            ("prescription-items","Add item to draft",&[("prescription_id","Prescription ID"),("medication_name","Medication name"),("dosage","Recorded dosage"),("frequency","Frequency"),("duration","Duration")]),
            ("publish","Publish prescription to patient",&[("prescription_id","Prescription ID")])],
        ("payments",Admin|Accountant)=>vec![
            ("payments","Record pending payment",&[("appointment_id","Appointment ID (from Billing appointments)"),("amount","Amount (TRY, e.g. 125.50)"),("payment_method","Method: cash / card / bank_transfer")]),
            ("payment-status","Update payment status",&[("payment_id","Payment ID"),("status","Status: paid / refunded")])],
        _=>vec![]
    }
}

#[derive(Properties,PartialEq)]
struct EntryProps {
    action: &'static str,
    title: &'static str,
    fields: Vec<(String,String)>,
    reload: Callback<()>,
}
#[function_component]
fn EntryForm(props:&EntryProps)->Html {
    let api=use_api();
    let values=use_state(BTreeMap::<String,String>::new);
    let error=use_state(||None::<String>);
    let notice=use_state(||None::<String>);
    let busy=use_state(||false);
    let onsubmit={
        let (values,error,notice,busy,reload)=(values.clone(),error.clone(),notice.clone(),busy.clone(),props.reload.clone());
        let path=format!("/api/clinic/{}",props.action);
        Callback::from(move |event:SubmitEvent|{
            event.prevent_default();
            if *busy{return;}
            busy.set(true);error.set(None);notice.set(None);
            let (api,values,error,notice,busy,reload,path)=(api.clone(),values.clone(),error.clone(),notice.clone(),busy.clone(),reload.clone(),path.clone());
            spawn_local(async move{
                match api.post::<_,Value>(&path,&*values).await {
                    Ok(_)=>{values.set(BTreeMap::new());notice.set(Some("Saved successfully".into()));reload.emit(());},
                    Err(e)=>error.set(Some(e.message)),
                }
                busy.set(false);
            });
        })
    };
    html!{
        <section class="card">
            <h2>{props.title}</h2>
            <Alert message={(*error).clone()}/>
            <Alert message={(*notice).clone()} kind="success"/>
            <form {onsubmit}>
                <div class="clinic-form-grid">
                    {for props.fields.iter().map(|(key,label)|{
                        let value=values.get(key).cloned().unwrap_or_default();
                        let state=values.clone();let k=key.clone();
                        let oninput=Callback::from(move |v:String|{let mut next=(*state).clone();next.insert(k.clone(),v);state.set(next);});
                        html!{<Input label={label.clone()} {value} {oninput}/>}
                    })}
                </div>
                <button class="btn primary" type="submit" disabled={*busy}>{if *busy{"Saving…"}else{"Save"}}</button>
            </form>
        </section>
    }
}

#[derive(Properties,PartialEq)]
struct TableProps { rows:Vec<Value> }
#[function_component]
fn RecordTable(props:&TableProps)->Html{
    if props.rows.is_empty(){return html!{<p class="muted">{"No accessible records yet."}</p>};}
    let columns:BTreeSet<String>=props.rows.iter().filter_map(Value::as_object).flat_map(|r|r.keys().cloned()).collect();
    let mut columns:Vec<String>=columns.into_iter().collect();
    if let Some(pos)=columns.iter().position(|c|c=="id"){let id=columns.remove(pos);columns.insert(0,id);}
    html!{
        <div class="table-wrap clinic-table"><table>
            <thead><tr>{for columns.iter().map(|c|html!{<th>{c.replace('_'," ")}</th>})}</tr></thead>
            <tbody>{for props.rows.iter().map(|r|html!{<tr>{for columns.iter().map(|c|html!{
                <td>{display(&r[c.as_str()])}</td>
            })}</tr>})}</tbody>
        </table></div>
    }
}
fn display(value:&Value)->Html{
    match value{
        Value::Null=>html!{"—"},
        Value::String(s)=>html!{s.clone()},
        Value::Array(items)=>html!{<ul>{for items.iter().map(|item|html!{<li>{display(item)}</li>})}</ul>},
        Value::Object(fields)=>html!{<dl>{for fields.iter().map(|(k,v)|html!{<><dt>{k.replace('_'," ")}</dt><dd>{display(v)}</dd></>})}</dl>},
        other=>html!{other.to_string()},
    }
}
