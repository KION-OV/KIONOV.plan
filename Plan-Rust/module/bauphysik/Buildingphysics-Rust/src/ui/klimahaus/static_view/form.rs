use crate::{
    klimahaus::static137::{self as kh, Input, OBJECT, Run, Settings, services},
    model::Lang,study::Study,
    ui::{pages::{empty,n,summary,table},style::*}
};
use egui::{ComboBox, Rect, ScrollArea, Ui};
use std::thread::JoinHandle;
include!("../../fach/job.rs");
mod review;
mod rooms;
#[derive(Default)]
pub struct Forms{
    rules:review::Drafts,
    stamp:String,
    page:usize,
}
impl Forms{
    pub fn pending(&self,s:&Study)->bool{!self.rules.pending(s).0.is_empty()}
    pub fn show(&mut self,ui:&mut Ui,s:&Study,run:&Run,stamp:&str)->Option<Settings>{
        let l=s.lang;
        if !matches!(self.page,10|19|22){self.page=10;}
        ui.horizontal_wrapped(|ui|{
            ui.selectable_value(&mut self.page,10,l.t("Anforderungen und Nature","Requisiti e Nature"));
            ui.selectable_value(&mut self.page,19,l.t("Haustechnik","Impianti"));
            ui.selectable_value(&mut self.page,22,l.t("Mobilität","Mobilità"));
        });
        let editor=self.rules.current(s);
        if self.stamp!=stamp{editor.synchronize(stamp);self.stamp=stamp.to_owned();}
        let mut next=None;
        egui::ScrollArea::horizontal().id_salt("kh-form").show(ui,|ui|{
            let (_,r)=ui.allocate_space(egui::vec2(ui.available_width().max(930.),550.));
            next=editor.page(ui,r,l,s,run,&mut self.page,stamp);
        });
        next
    }
}
