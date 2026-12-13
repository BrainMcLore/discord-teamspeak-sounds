using System;
using System.IO;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Diagnostics;
using System.Security.Principal;
using System.Text.RegularExpressions;

namespace DiscordSoundLauncher {
 public sealed partial class ModernLauncher {
  static string StartupLink { get {return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Startup),"SoundSpace Phoenix check.lnk");} }
  static string ProfileFile { get {return Path.Combine(Packs.DataRoot,"phoenix-profile.txt");} }
  static string TaskName { get {return "SoundSpace Phoenix "+WindowsIdentity.GetCurrent().User.Value;} }
  static string Executable { get {return System.Reflection.Assembly.GetExecutingAssembly().Location;} }
  static string[] Roots(){
   return new[]{Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"Discord"),
    Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),Environment.UserName,"Discord")};
  }
  static string Phoenix(){
   foreach(var dir in Roots()){
    var file=Path.Combine(dir,"launcher_settings.toml");
    if(!File.Exists(file)||!Regex.IsMatch(File.ReadAllText(file),"(?im)^\\s*distribution\\s*=\\s*\"phoenix\""))continue;
    return Directory.GetDirectories(dir,"phoenix-*").Where(x=>Regex.IsMatch(Path.GetFileName(x),@"^phoenix-\d+\.\d+\.\d+$")&&File.Exists(Path.Combine(x,"Discord.exe")))
      .OrderByDescending(x=>Version.Parse(Path.GetFileName(x).Substring(8))).FirstOrDefault();
   }
   return null;
  }
  public static bool NeedsCheck(){
   if(!File.Exists(StartupLink)||!File.Exists(ProfileFile))return false;
   var dir=Phoenix();
   return dir!=null && !File.Exists(Path.Combine(dir,"Discord.exe.soundspace-original.exe"));
  }
  static dynamic Scheduler(){
   dynamic service=Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
   service.Connect();return service;
  }
  static void RegisterEvent(){
   dynamic service=Scheduler(),task=service.NewTask(0);
   string user=WindowsIdentity.GetCurrent().User.Value;
   task.Principal.UserId=user;task.Principal.LogonType=3;
   task.RegistrationInfo.Description="SoundSpace: check Phoenix version on Discord launch. Never patches automatically.";
   task.Settings.DisallowStartIfOnBatteries=false;task.Settings.StopIfGoingOnBatteries=false;
   task.Settings.ExecutionTimeLimit="PT0S";
   dynamic trigger=task.Triggers.Create(0);
   var tests=Roots().Select(x=>"Data[@Name='NewProcessName']="+ "'"+System.Security.SecurityElement.Escape(Path.Combine(x,"Discord.exe"))+"'");
   trigger.Subscription="<QueryList><Query Id='0' Path='Security'><Select Path='Security'>*[System[EventID=4688] and EventData[("+String.Join(" or ",tests)+") and Data[@Name='SubjectUserSid']='"+user+"']]</Select></Query></QueryList>";
   dynamic action=task.Actions.Create(0);action.Path=Executable;action.Arguments="--check-phoenix";
   service.GetFolder(@"\").RegisterTaskDefinition(TaskName,task,6,user,null,3);
  }
  public static void DisableChecks(){
   File.Delete(StartupLink);
   try{Scheduler().GetFolder(@"\").DeleteTask(TaskName,0);}
   catch(System.IO.FileNotFoundException){}
   catch(System.Runtime.InteropServices.COMException ex){if(ex.ErrorCode!=unchecked((int)0x80070002))throw;}
  }
  void CheckLabels(){
   C<Button>("ChecksButton").Content=File.Exists(StartupLink)?
    L("Отключить проверки","Disable checks","Вимкнути перевірки"):
    L("Включить проверки","Enable checks","Увімкнути перевірки");
   C<TextBlock>("ChecksInfo").Text=L(
    "Phoenix • Проверка при входе в Windows и открытии SoundSpace. При запуске Discord нужна поддержка аудита Windows. Замена только после подтверждения.",
    "Phoenix • Check at sign-in and when opening SoundSpace. Discord launch checks require Windows process auditing. Changes require confirmation.",
    "Phoenix • Перевірка під час входу в Windows та відкриття SoundSpace. Для запуску Discord потрібен аудит Windows. Заміна лише після підтвердження.");
  }
  void ToggleChecks(){
   if(File.Exists(StartupLink)){try{DisableChecks();}finally{CheckLabels();}return;}
   if(MessageBox.Show(Window,L("Добавить ярлык проверки в автозагрузку и задачу проверки запуска Discord в планировщик Windows?","Add a Startup shortcut and a Windows scheduled task to check on Discord launch?","Додати ярлик в автозавантаження й завдання перевірки запуску Discord у планувальник Windows?"),"SoundSpace",MessageBoxButton.YesNo,MessageBoxImage.Question,MessageBoxResult.No)!=MessageBoxResult.Yes)return;
   dynamic shell=Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell"));
   dynamic link=shell.CreateShortcut(StartupLink);
   link.TargetPath=Executable;link.Arguments="--check-phoenix";link.Description="SoundSpace Phoenix update check";link.Save();
   CheckLabels();
   string result=L("Проверка при входе включена. ","Sign-in check enabled. ","Перевірку під час входу увімкнено. ");
   try{RegisterEvent();result+=L("Задача создана. Срабатывание зависит от аудита запуска процессов Windows.","Task registered. Requires Windows process creation auditing.","Завдання створено. Потрібен аудит запуску процесів Windows.");}
   catch(Exception ex){result+=L("Проверка запуска Discord недоступна. ","Discord launch trigger unavailable. ","Перевірка запуску Discord недоступна. ")+ex.Message;}
   Log(result);MessageBox.Show(Window,result,"SoundSpace");
  }
  void OfferProfile(){
   if(!NeedsCheck())return;
   var dir=Phoenix();
   var id=Guid.ParseExact(File.ReadAllText(ProfileFile),"N");
   var folder=Path.Combine(Packs.DataRoot,"profiles",id.ToString("N"));
   var files=Directory.GetFiles(Path.Combine(folder,"sounds"));
   string msg=Path.GetFileName(dir)+" • "+L("Звуки сброшены. Открыть последний применённый набор? Закрой Discord и нажми «Применить».","Sounds reset. Load your last applied set? Quit Discord, then click Apply.","Звуки скинуто. Завантажити останній набір? Закрий Discord і натисни «Застосувати».");
   if(MessageBox.Show(Window,msg,"SoundSpace",MessageBoxButton.YesNo)!=MessageBoxResult.Yes)return;
   foreach(var key in Packs.Keys){
    var file=files.SingleOrDefault(x=>Path.GetFileNameWithoutExtension(x)==key);
    sounds[key]=file;enabled[key].IsChecked=file!=null;
   }
   C<TextBlock>("CurrentPack").Text="Phoenix • "+Path.GetFileName(dir);
   View("Library");Save();Log(msg);
  }
 }
}
