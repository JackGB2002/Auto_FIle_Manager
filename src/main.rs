use core::panic;
use glob::Pattern;
use serde::{Deserialize, Serialize, de::value::Error};
use serde_json::{self, error};
use std::fs::DirEntry;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{clone, io};
use std::{f32::consts::E, fs};

//TODO: Move these constants to within a class once that's implemented:
//NOTE: These will be populated by the user at initial configuration upon starting a new managed directory
//==========================================//
//----- File Paths and Config Dirs ---------//
//==========================================//

//TODO: Move this to a propper config file once that has been defined
//The shadow config directory where config files and cached data is stored
const CONFIG_DIR: &str = "/home/jack/Documents/Auto_FIle_Manager/Test_Data/Dir_Config";
const TARGET_DIR: &str = "/home/jack/Documents/Auto_FIle_Manager/Test_Data/Dir_A";

//==========================================//
//------ File Processing Taks Structs ------//
//==========================================//

//TODO: Decide on a Final format for this:
pub struct Task {
    pub move_order: String,
    pub source_path: String,
}

//==========================================//
//------ JSON Directory Config Structs------//
//==========================================//

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Root {
    #[serde(rename = "rule_sets")]
    pub rule_sets: Vec<RuleSet>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
//#[serde(rename_all = "camelCase")]
pub struct RuleSet {
    pub name: String,
    pub rules: Vec<Rule>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
//#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub path: String,
    pub age: Age,
    pub include: bool,
    #[serde(rename = "access_frequency")]
    pub access_frequency: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
//#[serde(rename_all = "camelCase")]
pub struct Age {
    pub days: i64,
    pub hours: i64,
    pub minutes: i64,
    pub seconds: i64,
    #[serde(default)]
    pub match_if_older: Option<bool>
}

//TODO: Come up with a better name for "move_order"

/**
 * Gets all of the include/exclude rules in the currend directory
 * for the specified move order
 *
 * path: Path to the directory in question
 * move_order: string identifier of the move
 */
fn get_rules(path: String, move_order: String) -> Result<Vec<Rule>, std::io::Error> {
    //Check if Path is valid
    let rule_string: String = match fs::read_to_string(path + "autosnt.config") {
        Err(err) => return Err(err),
        Ok(result_string) => result_string,
    };
    //println!("{rule_string}");
    let root: Root = match serde_json::from_str(&rule_string) {
        Err(err) => panic!("{:?}", err), //TODO: Handle this error
        Ok(result) => result,
    };

    for rule_set in root.rule_sets.iter() {
        if (rule_set.name == move_order) {
            return Ok(rule_set.rules.clone());
        }
    }

    //TODO: Handle this error with the write type and message
    return Err(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "File not found",
    ));
}

fn age_to_seccongs(age: &Age) -> u64 {
    let mut total_secconds: i64 = 0;

    total_secconds += age.seconds;
    total_secconds += age.minutes * 60;
    total_secconds += age.hours * 60 * 60;
    total_secconds += age.days * 24 * 60 * 60;

    return total_secconds.abs() as u64;
}

//TODO: Expand the return type to have a result and an error type
//TODO: Rename this function and make it handle rules with older/younger include option
fn match_age(path: &String, rule: &Rule) -> bool {
    let _path: &Path = Path::new(path);

    let threshold: u64 = age_to_seccongs(&rule.age);


    let match_on_older = match rule.age.match_if_older {
        Some(result) => {
            result
        }
        None => {
            true //The default behaviour is to match age if file is older 
        }
    };

    let age = match fs::metadata(_path) {
        Err(_err) => return false,
        Ok(metadata) => match metadata.created() {
            Err(err) => {
                return false;
            }
            Ok(created) => match created.elapsed() {
                Err(_err) => return false,
                Ok(duration) => duration,
            },
        },
    };


    let n_secconds = age.as_secs();


    //If it is older and the rule says to match on older
    if(age.as_secs() >= threshold &&  match_on_older){
        let rule_string = rule.path.clone();
        println!("Rule: {rule_string}");
        println!("Older: Age: {n_secconds} , Threshold: {threshold}");
        return true;
    }
    else if(age.as_secs() < threshold && !match_on_older){
        
        println!("Younger: Age: {n_secconds} , Threshold: {threshold}");
        return true;
    }

    return false;
}

fn apply_rule(path: &String, rule: &Rule) -> Result<bool, bool> {
    /**TODO:
     * Check if path is a dir or a file
     * if file get age
     * check age against age portion of rule
     * apply search for rule string to path
     * return final result
     */
    let mut time_appropriate = false;
    let mut path_appropriate: bool = false;
    let mut n_accesses_approptiate: bool = false;

    let _path: &Path = Path::new(path);

    //----- 1. Check that the Path matches the rule and is thus applicable -----//

    let matcher = match Pattern::new(&rule.path) {
        Err(err) => {
            panic!("Failed to create Pattern")
        } //TODO: Handle this properly
        Ok(result) => result,
    };

    //TODO: Investigate if this is the best way to achieve this :
    path_appropriate = matcher.matches_path(_path);


    // ------ Logging of Path Matching info -----//

    //TODO: Remove this at a later date: 
    /*
    let path_string = path.clone();
    let rule_string: String = rule.path.clone();
    println!("apply_rule: Path: {path_string}, Rule: {rule_string} path match {path_appropriate}");
    */
    //If the rule is not applicable to this path -> return err
    if(!path_appropriate){
        return Err(false);
    }


    if (_path.is_dir()) {
        
        //TODO: Decide if this should be the default behaviour...
        //Never check the time since access of a directory

        time_appropriate = true;
    } else {
        if (rule.access_frequency == 0) {
            //Just check the age as an actual age (Is the file mTime older/younger than age)
            time_appropriate = match_age(path, rule);
        } else {
            //TODO:
            //Calculate if the the file has been accessed or modified since the last search run
            //Increment the counter of n_Accesses
            //If the n_Accesses > access_frequency -> Is elligable
            //Else decay out older n_Accesss logs which don't count anymore
            time_appropriate = true;
        }
    }



    //TODO: Handle the number of accesses check properly, for now we skip it:
    n_accesses_approptiate = true;

    //If all checks return true, the rule should be applied to the supplied path
    if (time_appropriate & n_accesses_approptiate) {
        return Ok(rule.include.clone());
    }else {
        return Err(false);
    }
}

fn apply_rules(path: String, rules: Vec<Rule>) -> bool {
    let mut actionable: bool = false;

    //println!("apply_rules: {path}");

    for rule in rules.iter() {
        match apply_rule(&path, rule) {
            Err(_err) => {}
            Ok(result) => {
                actionable = result;
            }
        }
    }

    return actionable;
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Hello, world!");

    let directory: &Path = Path::new("/home/jack/Documents/Auto_FIle_Manager/Test_Data/Dir_A");

    if directory.is_dir() {
        let result = get_directory_actions("/".to_string(), "Dir_A-Decay".to_string(), &Vec::new());

        match result {
            Err(_err) => {}
            Ok(rules) => {
                for rule in rules.iter() {
                    let source_path = rule.source_path.clone();
                    println!("Task path : {source_path}")
                }
            }
        }
    }

    Ok(())
}

fn get_directory_actions(
    path: String,
    move_order: String,
    current_rules: &Vec<Rule>,
) -> Result<Vec<Task>, std::io::Error> {
    //-----Return Vector of Tasks-----//
    let mut return_tasks: Vec<Task> = Vec::new();

    //println!("get_directory_actions: {path}");

    //Apply current rules to path

    //------Read the Directory for Files to Process -----//
    let target_dir_path = TARGET_DIR.to_string() + &path;
    let config_dir_path: String = CONFIG_DIR.to_string() + &path;

    /*
    if (!apply_rules(target_dir_path.clone(), current_rules.clone())) {
        return Ok(return_tasks);
    }
    */
    //println!("{config_dir_path}");

    let _path: &Path = Path::new(&target_dir_path);

    if _path.is_dir() {
        //TODO: Check if there are new config conditions within this directory.
        let mut dir_specific_rules: Vec<Rule> =
            match get_rules(config_dir_path.clone() + "/", move_order.clone()) {
                Err(_err) => Vec::new(),
                Ok(result) => result,
            };

        let mut new_rules: Vec<Rule> = Vec::new();
        new_rules.append(&mut current_rules.clone());
        new_rules.append(&mut dir_specific_rules);

        let accessor = std::fs::read_dir(_path)?;
        for entry in accessor {
            match entry {
                Err(_err) => {}
                Ok(item) => {
                    //TODO: Decide how to handle errors from recursive calls:

                    let new_path: String = match item.path().into_string() {
                        Err(_err) => panic!("Error"), //TODO: Decide how to properly handle this
                        Ok(result) => result.replace(TARGET_DIR, ""),
                    };
                    return_tasks.append(&mut get_directory_actions(
                        new_path,
                        move_order.clone(),
                        &new_rules,
                    )?);
                }
            }
        }
    } else {
        // TODO: Decide what to do when the path is a file or does not exist

        if (apply_rules(target_dir_path.clone(), current_rules.clone())) {
            return_tasks.push(Task {
                move_order: move_order,
                source_path: path,
            });
            return Ok(return_tasks);
        }

        //TODO: Check if it is a valid file
    }
    return Ok(return_tasks);
}
